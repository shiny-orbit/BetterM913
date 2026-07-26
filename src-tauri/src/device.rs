use std::{
    cmp::Reverse,
    collections::HashSet,
    ffi::CString,
    thread,
    time::{Duration, Instant},
};

use anyhow::{bail, Context, Result};
use hidapi::HidApi;

use crate::{
    models::{
        BatteryState, BatteryStatus, DeviceInfo, DevicePreference, DeviceRevision, InterfaceRole,
        Profile, Transport,
    },
    protocol::{self, Packet, PACKET_SIZE},
};

pub const ARESON_VID: u16 = 0x25a7;
pub const ARESON_WIRELESS_PID: u16 = 0xfa07;
pub const ARESON_WIRED_PID: u16 = 0xfa08;

const ARESON_CONFIG_USAGE_PAGE: u16 = 0xff02;
const ARESON_CONFIG_USAGE: u16 = 0x0002;
const ARESON_CONFIG_COLLECTION: u8 = 0x07;

const ARESON_ACK_USAGE_PAGE: u16 = 0xff01;
const ARESON_ACK_USAGE: u16 = 0x0000;
const ARESON_ACK_COLLECTION: u8 = 0x05;
const ARESON_ACK_REPORT_ID: u8 = 0x09;
const ARESON_POWER_COMMAND: u8 = 0x04;
const ARESON_POWER_RESPONSE_MIN_LEN: usize = 8;
// The Areson receiver needs a 10 ms interval between command-7 EEPROM writes.
// Without this pacing the receiver can drop a packet while several profile
// sections are being written, leaving the previous lighting effect active.
const ARESON_WRITE_INTERVAL: Duration = Duration::from_millis(10);

// The receiver exposes a vendor feature report in addition to the command
// exchange. It is a percentage-only fallback and is never used for writes.
const ARESON_STATUS_FEATURE_COLLECTION: u8 = 0x06;
const ARESON_STATUS_FEATURE_USAGE_PAGE: u16 = 0xff04;
const ARESON_STATUS_FEATURE_USAGE: u16 = 0x0002;
const ARESON_STATUS_REPORT_ID: u8 = 0x06;
const ARESON_STATUS_FEATURE_PAYLOAD_LEN: usize = 7;
const ARESON_STATUS_BATTERY_FIELD_INDEX: usize = ARESON_STATUS_FEATURE_PAYLOAD_LEN - 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AresonBatteryTelemetry {
    percentage: u8,
    charging: Option<bool>,
}

pub fn enumerate() -> Result<Vec<DeviceInfo>> {
    let api = HidApi::new().context("Could not initialize the Windows HID API")?;
    let mut devices: Vec<_> = api
        .device_list()
        .filter_map(|device| {
            let (revision, transport) = classify(device.vendor_id(), device.product_id())?;
            let path = device.path().to_string_lossy().into_owned();
            let mi = parse_mi(&path).or_else(|| {
                (device.interface_number() >= 0).then_some(device.interface_number() as u8)
            });
            let collection = parse_collection(&path);
            let interface_role = classify_interface(
                revision,
                mi,
                device.interface_number(),
                collection,
                device.usage_page(),
                device.usage(),
            );
            let write_safe = is_confirmed_write_collection(
                revision,
                mi,
                collection,
                device.usage_page(),
                device.usage(),
            );
            let selection_reason = selection_reason(
                interface_role,
                mi,
                collection,
                device.interface_number(),
                write_safe,
            );

            Some(DeviceInfo {
                path,
                vid: device.vendor_id(),
                pid: device.product_id(),
                revision,
                transport,
                product_string: device.product_string().map(ToOwned::to_owned),
                manufacturer_string: device.manufacturer_string().map(ToOwned::to_owned),
                serial_number: device.serial_number().map(ToOwned::to_owned),
                interface_number: device.interface_number(),
                mi,
                collection,
                usage_page: device.usage_page(),
                usage: device.usage(),
                interface_role,
                write_safe,
                selection_reason,
            })
        })
        .collect();

    devices.sort_by_key(|device| Reverse(interface_score(device)));
    let mut seen_paths = HashSet::new();
    devices.retain(|device| seen_paths.insert(device.path.to_ascii_lowercase()));
    Ok(devices)
}

fn is_status_feature(device: &DeviceInfo) -> bool {
    matches!(device.revision, DeviceRevision::Areson)
        && device.transport == Transport::Wireless
        && device.collection == Some(ARESON_STATUS_FEATURE_COLLECTION)
        && device.usage_page == ARESON_STATUS_FEATURE_USAGE_PAGE
        && device.usage == ARESON_STATUS_FEATURE_USAGE
}

fn quantize_battery_percentage(raw: u8) -> u8 {
    // Areson reports a raw 0-100 value while the user interface displays
    // battery in 10% steps.
    (((raw as u16 + 5) / 10) * 10).min(100) as u8
}

fn decode_areson_power_response(report: &[u8]) -> Option<AresonBatteryTelemetry> {
    // The Areson command-4 exchange sends report 0x08 and returns a matching
    // 0x09 response. Response byte 6 contains battery steps and byte 7 is the
    // firmware's external-power flag (0 = not charging, 1 = charging).
    let offset = match (report.first(), report.get(1)) {
        (Some(&ARESON_ACK_REPORT_ID), _) => 0,
        (_, Some(&ARESON_ACK_REPORT_ID)) => 1,
        _ => return None,
    };
    let report = report.get(offset..)?;
    if report.len() < ARESON_POWER_RESPONSE_MIN_LEN
        || report[1] != ARESON_POWER_COMMAND
        || report[2] != 0
    {
        return None;
    }

    let steps = report[6];
    if steps > 10 {
        return None;
    }
    let charging = match report[7] {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    };
    let telemetry = AresonBatteryTelemetry {
        percentage: steps * 10,
        charging,
    };
    tracing::debug!(
        percentage = telemetry.percentage,
        charging = ?telemetry.charging,
        report = ?report,
        "Areson command-4 battery response decoded"
    );
    Some(telemetry)
}

fn decode_areson_battery_feature(report: &[u8]) -> Option<u8> {
    // The Areson 25A7:FA07 receiver also exposes COL06 / FF04:0002 as a
    // vendor-defined feature report with seven 8-bit fields. Its final field
    // is a raw percentage; the trailing transport byte is not a status bit.
    // Windows HID stacks may add a leading zero or trailing padding, so both
    // report shapes are accepted.
    let offset = match (report.first(), report.get(1)) {
        (Some(&ARESON_STATUS_REPORT_ID), _) => 0,
        (_, Some(&ARESON_STATUS_REPORT_ID)) => 1,
        _ => return None,
    };
    let report = report.get(offset..)?;
    if report.len() < ARESON_STATUS_FEATURE_PAYLOAD_LEN + 1
        || report[1] != 0x00
        || report[2] != 0x02
    {
        return None;
    }
    let raw = report[ARESON_STATUS_BATTERY_FIELD_INDEX + 1];
    if raw > 100 {
        return None;
    }
    let percentage = quantize_battery_percentage(raw);
    tracing::debug!(raw_percentage = raw, displayed_percentage = percentage, report = ?report, "Areson battery report decoded");
    Some(percentage)
}

fn read_areson_battery_feature(device: &DeviceInfo) -> Option<u8> {
    let api = HidApi::new().ok()?;
    let path = CString::new(device.path.as_bytes()).ok()?;
    let handle = api.open_path(&path).ok()?;
    let mut report = [0u8; 64];
    report[0] = ARESON_STATUS_REPORT_ID;
    let size = handle.get_feature_report(&mut report).ok()?;
    decode_areson_battery_feature(&report[..size.min(report.len())])
}

fn read_areson_battery_command(device: &DeviceInfo) -> Option<AresonBatteryTelemetry> {
    if !is_confirmed_write_collection(
        device.revision,
        device.mi,
        device.collection,
        device.usage_page,
        device.usage,
    ) {
        return None;
    }

    let api = HidApi::new().ok()?;
    let (config_handle, ack_handle) = open_channel_pair(&api, device).ok()?;
    drain_ack_queue(&ack_handle);

    let mut command = [0u8; PACKET_SIZE];
    command[0] = 0x08;
    command[1] = ARESON_POWER_COMMAND;
    command[PACKET_SIZE - 1] = protocol::compute_host_checksum(&command);
    send_packet(&config_handle, device.revision, &command).ok()?;

    let response = read_ack_for_command(&ack_handle, ARESON_POWER_COMMAND).ok()?;
    decode_areson_power_response(&response)
}

pub fn battery_status(devices: &[DeviceInfo], preference: DevicePreference) -> BatteryStatus {
    if devices.is_empty() {
        return BatteryStatus::disconnected();
    }
    let wired_present = devices
        .iter()
        .any(|device| device.transport == Transport::Wired);
    let wireless_present = devices
        .iter()
        .any(|device| device.transport == Transport::Wireless);

    let selected_present = match preference {
        DevicePreference::Auto => wired_present || wireless_present,
        DevicePreference::Wireless => wireless_present,
        DevicePreference::Wired => wired_present,
    };
    if !selected_present {
        return BatteryStatus::disconnected();
    }

    // A USB connection powers and charges the M913 even when the wireless
    // receiver remains connected. In automatic mode the wired channel is the
    // active connection; with a wireless preference it still matters for the
    // physical charging indicator.
    if matches!(preference, DevicePreference::Wired)
        || (matches!(preference, DevicePreference::Auto) && wired_present)
    {
        return BatteryStatus {
            state: BatteryState::Wired,
            percentage: None,
            charging: Some(true),
            estimated: false,
        };
    }

    let command_telemetry = select_configuration_device(devices, preference)
        .filter(|device| device.transport == Transport::Wireless)
        .and_then(read_areson_battery_command);
    let feature_percentage = devices
        .iter()
        .filter(|device| is_status_feature(device))
        .find_map(read_areson_battery_feature);

    match command_telemetry {
        Some(telemetry) => BatteryStatus {
            state: BatteryState::Reported,
            percentage: Some(telemetry.percentage),
            charging: telemetry.charging.or_else(|| wired_present.then_some(true)),
            estimated: false,
        },
        None => match feature_percentage {
            Some(value) => BatteryStatus {
                state: BatteryState::Reported,
                percentage: Some(value),
                charging: wired_present.then_some(true),
                estimated: false,
            },
            None => BatteryStatus {
                state: BatteryState::Unavailable,
                percentage: None,
                charging: wired_present.then_some(true),
                estimated: false,
            },
        },
    }
}

fn has_unique_ack(devices: &[DeviceInfo], config: &DeviceInfo) -> bool {
    devices
        .iter()
        .filter(|device| {
            device.vid == config.vid
                && device.pid == config.pid
                && matches!(device.interface_role, InterfaceRole::Acknowledgement)
        })
        .count()
        == 1
}

pub fn device_key(device: &DeviceInfo) -> String {
    format!(
        "{:04x}:{:04x}:{:?}",
        device.vid, device.pid, device.transport
    )
}

pub fn select_configuration_device(
    devices: &[DeviceInfo],
    preference: DevicePreference,
) -> Option<&DeviceInfo> {
    let mut configs: Vec<_> = devices
        .iter()
        .filter(|device| device.write_safe && has_unique_ack(devices, device))
        .collect();

    configs.sort_by_key(|device| {
        let preferred = match preference {
            DevicePreference::Auto => matches!(device.transport, Transport::Wired),
            DevicePreference::Wireless => matches!(device.transport, Transport::Wireless),
            DevicePreference::Wired => matches!(device.transport, Transport::Wired),
        };
        Reverse((preferred, matches!(device.transport, Transport::Wired)))
    });

    match preference {
        DevicePreference::Wireless => configs
            .into_iter()
            .find(|device| device.transport == Transport::Wireless),
        DevicePreference::Wired => configs
            .into_iter()
            .find(|device| device.transport == Transport::Wired),
        DevicePreference::Auto => configs.into_iter().next(),
    }
}

fn classify(vid: u16, pid: u16) -> Option<(DeviceRevision, Transport)> {
    match (vid, pid) {
        (ARESON_VID, ARESON_WIRELESS_PID) => Some((DeviceRevision::Areson, Transport::Wireless)),
        (ARESON_VID, ARESON_WIRED_PID) => Some((DeviceRevision::Areson, Transport::Wired)),
        _ => None,
    }
}

fn parse_mi(path: &str) -> Option<u8> {
    let lower = path.to_ascii_lowercase();
    let start = lower.find("mi_")? + 3;
    let value = lower.get(start..start + 2)?;
    u8::from_str_radix(value, 16).ok()
}

fn parse_collection(path: &str) -> Option<u8> {
    let lower = path.to_ascii_lowercase();
    let start = lower.find("&col").or_else(|| lower.find("#col"))? + 4;
    let value = lower.get(start..start + 2)?;
    u8::from_str_radix(value, 16).ok()
}

fn is_confirmed_write_collection(
    revision: DeviceRevision,
    mi: Option<u8>,
    collection: Option<u8>,
    usage_page: u16,
    usage: u16,
) -> bool {
    matches!(revision, DeviceRevision::Areson)
        && mi == Some(1)
        && collection == Some(ARESON_CONFIG_COLLECTION)
        && usage_page == ARESON_CONFIG_USAGE_PAGE
        && usage == ARESON_CONFIG_USAGE
}

fn is_confirmed_ack_collection(
    revision: DeviceRevision,
    mi: Option<u8>,
    collection: Option<u8>,
    usage_page: u16,
    usage: u16,
) -> bool {
    matches!(revision, DeviceRevision::Areson)
        && mi == Some(1)
        && collection == Some(ARESON_ACK_COLLECTION)
        && usage_page == ARESON_ACK_USAGE_PAGE
        && usage == ARESON_ACK_USAGE
}

fn classify_interface(
    revision: DeviceRevision,
    mi: Option<u8>,
    interface_number: i32,
    collection: Option<u8>,
    usage_page: u16,
    usage: u16,
) -> InterfaceRole {
    if is_confirmed_write_collection(revision, mi, collection, usage_page, usage) {
        InterfaceRole::Configuration
    } else if is_confirmed_ack_collection(revision, mi, collection, usage_page, usage) {
        InterfaceRole::Acknowledgement
    } else if mi == Some(0) || (interface_number == 0 && usage_page == 0x0001 && usage == 0x0002) {
        InterfaceRole::Mouse
    } else if interface_number >= 0 || mi.is_some() {
        InterfaceRole::Auxiliary
    } else {
        InterfaceRole::Unknown
    }
}

fn selection_reason(
    role: InterfaceRole,
    mi: Option<u8>,
    collection: Option<u8>,
    interface_number: i32,
    write_safe: bool,
) -> String {
    if write_safe {
        return "Confirmed Areson configuration channel: MI_01/COL07, usage FF02:0002, 17-byte feature report".to_owned();
    }

    match role {
        InterfaceRole::Mouse => {
            "MI_00 / normal mouse input interface; never use it for configuration writes".to_owned()
        }
        InterfaceRole::Acknowledgement => {
            "Confirmed acknowledgement channel: MI_01/COL05, usage FF01:0000, 17-byte input report"
                .to_owned()
        }
        InterfaceRole::Auxiliary => {
            let mi_text = mi
                .map(|value| format!("MI_{value:02X}"))
                .unwrap_or_else(|| format!("Interface {interface_number}"));
            let col_text = collection
                .map(|value| format!("COL{value:02X}"))
                .unwrap_or_else(|| "COL??".to_owned());
            format!("{mi_text}/{col_text} is an auxiliary HID collection and not a write or acknowledgement channel")
        }
        InterfaceRole::Unknown => "The interface role could not be determined safely".to_owned(),
        InterfaceRole::Configuration => {
            "A configuration candidate was found but not fully confirmed".to_owned()
        }
    }
}

fn interface_score(device: &DeviceInfo) -> i32 {
    let mut score = 0;
    if device.write_safe {
        score += 1000;
    }
    if matches!(device.interface_role, InterfaceRole::Acknowledgement) {
        score += 500;
    }
    if matches!(device.interface_role, InterfaceRole::Configuration) {
        score += 200;
    }
    if device.mi == Some(1) {
        score += 100;
    }
    if device.usage_page >= 0xff00 {
        score += 25;
    }
    if matches!(device.transport, Transport::Wired) {
        score += 10;
    }
    score
}

fn ensure_write_target(device: &DeviceInfo) -> Result<()> {
    if !device.write_safe {
        let mi = device
            .mi
            .map(|value| format!("MI_{value:02X}"))
            .unwrap_or_else(|| format!("Interface {}", device.interface_number));
        let collection = device
            .collection
            .map(|value| format!("COL{value:02X}"))
            .unwrap_or_else(|| "COL??".to_owned());
        bail!(
            "Write access to {mi}/{collection} blocked: {}. Expected exactly MI_01/COL07 with usage FF02:0002.",
            device.selection_reason
        );
    }
    Ok(())
}

fn unique_ack_device(config: &DeviceInfo) -> Result<DeviceInfo> {
    let matches: Vec<_> = enumerate()?
        .into_iter()
        .filter(|candidate| {
            candidate.vid == config.vid
                && candidate.pid == config.pid
                && matches!(candidate.interface_role, InterfaceRole::Acknowledgement)
        })
        .collect();

    match matches.as_slice() {
        [device] => Ok(device.clone()),
        [] => bail!(
            "No unique Areson acknowledgement channel was found. Expected MI_01/COL05 with usage FF01:0000 and a 17-byte input report."
        ),
        _ => bail!(
            "Multiple matching acknowledgement channels were found. The write was blocked."
        ),
    }
}

fn open_channel_pair(
    api: &HidApi,
    config: &DeviceInfo,
) -> Result<(hidapi::HidDevice, hidapi::HidDevice)> {
    ensure_write_target(config)?;
    let ack = unique_ack_device(config)?;

    let config_path = CString::new(config.path.as_bytes())
        .context("Configuration HID path contains an embedded NUL")?;
    let ack_path =
        CString::new(ack.path.as_bytes()).context("ACK HID path contains an embedded NUL")?;

    let config_handle = api
        .open_path(&config_path)
        .context("Could not open Areson MI_01/COL07 feature-report channel")?;
    let ack_handle = api
        .open_path(&ack_path)
        .context("Could not open Areson MI_01/COL05 ACK channel")?;
    Ok((config_handle, ack_handle))
}

fn send_packet(
    handle: &hidapi::HidDevice,
    revision: DeviceRevision,
    packet: &Packet,
) -> Result<usize> {
    if !matches!(revision, DeviceRevision::Areson | DeviceRevision::Unknown) {
        bail!("This release supports Areson-based M913 devices only.");
    }
    handle
        .send_feature_report(packet)
        .context("HID feature report failed")?;
    Ok(PACKET_SIZE)
}

fn drain_ack_queue(ack_handle: &hidapi::HidDevice) {
    let mut buffer = [0u8; PACKET_SIZE];
    while ack_handle.read_timeout(&mut buffer, 0).unwrap_or(0) > 0 {}
}

fn read_ack_for_command(ack_handle: &hidapi::HidDevice, command: u8) -> Result<Packet> {
    let deadline = Instant::now() + Duration::from_millis(750);
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            bail!("Timed out waiting for Areson command 0x{command:02x} acknowledgement.");
        }
        let timeout = remaining.as_millis().min(750) as i32;
        let mut response = [0u8; PACKET_SIZE];
        let received = ack_handle
            .read_timeout(&mut response, timeout)
            .context("Reading Areson ACK report failed")?;
        if received == PACKET_SIZE && response[0] == ARESON_ACK_REPORT_ID && response[1] == command
        {
            return Ok(response);
        }
        if received > 0 {
            tracing::debug!(command, received, response = ?response, "Ignored unrelated Areson ACK report");
        }
    }
}

fn write_sequence(device: &DeviceInfo, packets: &[Packet]) -> Result<(usize, usize)> {
    ensure_write_target(device)?;
    let api = HidApi::new().context("Could not initialize HID API")?;
    let (config_handle, ack_handle) = open_channel_pair(&api, device)?;
    let mut written = 0usize;
    let mut acknowledgements = 0usize;

    for (index, packet) in packets.iter().enumerate() {
        drain_ack_queue(&ack_handle);
        thread::sleep(ARESON_WRITE_INTERVAL);
        send_packet(&config_handle, device.revision, packet)?;
        written += 1;

        let buffer = read_ack_for_command(&ack_handle, packet[1]).with_context(|| {
            format!(
                "Transfer stopped: the mouse did not acknowledge step {written}/{}",
                packets.len()
            )
        })?;

        acknowledgements += 1;
        tracing::debug!(packet_index = index + 1, ack = ?buffer, "Areson packet acknowledged");
    }

    Ok((written, acknowledgements))
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ApplySections {
    pub buttons: bool,
    pub performance: bool,
    pub lighting: bool,
}

impl ApplySections {
    pub fn all() -> Self {
        Self {
            buttons: true,
            performance: true,
            lighting: true,
        }
    }
    pub fn is_empty(self) -> bool {
        !self.buttons && !self.performance && !self.lighting
    }
}

#[derive(Debug, Clone)]
pub struct ApplyReport {
    pub message: String,
    pub packet_count: usize,
    pub completed_sections: Vec<&'static str>,
}

fn write_named_section(
    device: &DeviceInfo,
    section: &'static str,
    packets: Vec<Packet>,
    completed: &[&'static str],
) -> Result<usize> {
    write_sequence(device, &packets)
        .map(|(written, _)| written)
        .with_context(|| {
            let applied = if completed.is_empty() {
                "No earlier sections were changed".to_owned()
            } else {
                format!("Already applied: {}", completed.join(", "))
            };
            format!("{section} could not be applied. {applied}")
        })
}

/// Applies only the changed hardware sections of one profile.
pub fn apply_profile_sections(
    device: &DeviceInfo,
    profile: &Profile,
    writes_enabled: bool,
    sections: ApplySections,
) -> Result<ApplyReport> {
    ensure_write_target(device)?;
    if !writes_enabled {
        bail!("Mouse access is not enabled yet.");
    }
    if sections.is_empty() {
        return Ok(ApplyReport {
            message: format!("Profile “{}” is already active on the mouse.", profile.name),
            packet_count: 0,
            completed_sections: Vec::new(),
        });
    }

    let mut packet_count = 0usize;
    let mut completed = Vec::new();

    if sections.buttons {
        let packets = protocol::build_button_layout(device.revision, &profile.button_layout)
            .map_err(anyhow::Error::msg)?;
        packet_count += write_named_section(device, "Button assignments", packets, &completed)?;
        completed.push("buttons");
    }
    if sections.performance {
        let packets = protocol::build_performance_profile(device.revision, &profile.hardware)
            .map_err(anyhow::Error::msg)?;
        packet_count += write_named_section(device, "DPI and polling rate", packets, &completed)?;
        completed.push("DPI");
    }
    if sections.lighting {
        let packets = protocol::build_lighting_profile(device.revision, &profile.hardware)
            .map_err(anyhow::Error::msg)?;
        packet_count += write_named_section(device, "Lighting", packets, &completed)?;
        completed.push("lighting");
    }

    Ok(ApplyReport {
        message: format!(
            "Profile “{}” applied: {}.",
            profile.name,
            completed.join(", ")
        ),
        packet_count,
        completed_sections: completed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_windows_composite_interface_number() {
        assert_eq!(parse_mi(r"\\?\hid#vid_25a7&pid_fa07&mi_00#abc"), Some(0));
        assert_eq!(parse_mi(r"\\?\hid#vid_25a7&pid_fa07&mi_01#abc"), Some(1));
    }

    #[test]
    fn parses_windows_top_level_collection_number() {
        assert_eq!(
            parse_collection(r"\\?\hid#vid_25a7&pid_fa07&mi_01&col07#abc"),
            Some(7)
        );
        assert_eq!(
            parse_collection(r"\\?\hid#vid_25a7&pid_fa07&mi_00#abc"),
            None
        );
    }

    #[test]
    fn exact_areson_write_and_ack_collections_are_classified() {
        assert_eq!(
            classify_interface(DeviceRevision::Areson, Some(1), 1, Some(7), 0xff02, 0x0002),
            InterfaceRole::Configuration
        );
        assert_eq!(
            classify_interface(DeviceRevision::Areson, Some(1), 1, Some(5), 0xff01, 0x0000),
            InterfaceRole::Acknowledgement
        );
        assert_eq!(
            classify_interface(DeviceRevision::Areson, Some(1), 1, Some(2), 0xff03, 0x0000),
            InterfaceRole::Auxiliary
        );
    }

    fn test_device(
        pid: u16,
        transport: Transport,
        role: InterfaceRole,
        write_safe: bool,
    ) -> DeviceInfo {
        DeviceInfo {
            path: format!("device-{pid:04x}-{role:?}"),
            vid: ARESON_VID,
            pid,
            revision: DeviceRevision::Areson,
            transport,
            product_string: None,
            manufacturer_string: None,
            serial_number: None,
            interface_number: 1,
            mi: Some(1),
            collection: match role {
                InterfaceRole::Configuration => Some(7),
                InterfaceRole::Acknowledgement => Some(5),
                _ => None,
            },
            usage_page: 0,
            usage: 0,
            interface_role: role,
            write_safe,
            selection_reason: String::new(),
        }
    }

    #[test]
    fn automatic_selection_prefers_wired_when_both_connections_exist() {
        let devices = vec![
            test_device(
                ARESON_WIRELESS_PID,
                Transport::Wireless,
                InterfaceRole::Configuration,
                true,
            ),
            test_device(
                ARESON_WIRELESS_PID,
                Transport::Wireless,
                InterfaceRole::Acknowledgement,
                false,
            ),
            test_device(
                ARESON_WIRED_PID,
                Transport::Wired,
                InterfaceRole::Configuration,
                true,
            ),
            test_device(
                ARESON_WIRED_PID,
                Transport::Wired,
                InterfaceRole::Acknowledgement,
                false,
            ),
        ];
        let selected = select_configuration_device(&devices, DevicePreference::Auto).unwrap();
        assert_eq!(selected.transport, Transport::Wired);
        let wireless = select_configuration_device(&devices, DevicePreference::Wireless).unwrap();
        assert_eq!(wireless.transport, Transport::Wireless);
    }

    #[test]
    fn write_gate_requires_the_full_confirmed_tuple() {
        assert!(is_confirmed_write_collection(
            DeviceRevision::Areson,
            Some(1),
            Some(7),
            0xff02,
            0x0002
        ));
        assert!(!is_confirmed_write_collection(
            DeviceRevision::Areson,
            Some(1),
            Some(5),
            0xff01,
            0x0000
        ));
        assert!(!is_confirmed_write_collection(
            DeviceRevision::Compx,
            Some(1),
            Some(7),
            0xff02,
            0x0002
        ));
    }
}

#[cfg(test)]
mod battery_tests {
    use super::{
        battery_status, decode_areson_battery_feature, decode_areson_power_response,
        quantize_battery_percentage,
    };
    use crate::models::{
        BatteryState, DeviceInfo, DevicePreference, DeviceRevision, InterfaceRole, Transport,
    };

    #[test]
    fn decode_known_70_percent_report() {
        let report = [0x06, 0x00, 0x02, 0x64, 0x64, 0x64, 0x66, 0x44, 0xc9];
        assert_eq!(decode_areson_battery_feature(&report), Some(70));
    }

    #[test]
    fn decode_accepts_windows_padding_around_the_report() {
        let report = [0x00, 0x06, 0x00, 0x02, 0x64, 0x64, 0x64, 0x66, 0x44, 0x00];
        assert_eq!(decode_areson_battery_feature(&report), Some(70));
    }

    #[test]
    fn decode_official_power_response_as_not_charging() {
        let report = [0x09, 0x04, 0x00, 0x00, 0x00, 0x02, 0x07, 0x00, 0x00];
        assert_eq!(
            decode_areson_power_response(&report),
            Some(super::AresonBatteryTelemetry {
                percentage: 70,
                charging: Some(false),
            })
        );
    }

    #[test]
    fn decode_official_power_response_as_charging() {
        let report = [0x09, 0x04, 0x00, 0x00, 0x00, 0x02, 0x0a, 0x01, 0x00];
        assert_eq!(
            decode_areson_power_response(&report),
            Some(super::AresonBatteryTelemetry {
                percentage: 100,
                charging: Some(true),
            })
        );
    }

    #[test]
    fn power_response_accepts_a_leading_windows_padding_byte() {
        let report = [0x00, 0x09, 0x04, 0x00, 0x00, 0x00, 0x02, 0x08, 0x01];
        assert_eq!(
            decode_areson_power_response(&report),
            Some(super::AresonBatteryTelemetry {
                percentage: 80,
                charging: Some(true),
            })
        );
    }

    #[test]
    fn power_response_rejects_invalid_command_status_and_range() {
        assert_eq!(
            decode_areson_power_response(&[0x09, 0x03, 0x00, 0x00, 0x00, 0x02, 0x07, 0x00]),
            None
        );
        assert_eq!(
            decode_areson_power_response(&[0x09, 0x04, 0x01, 0x00, 0x00, 0x02, 0x07, 0x00]),
            None
        );
        assert_eq!(
            decode_areson_power_response(&[0x09, 0x04, 0x00, 0x00, 0x00, 0x02, 0x0b, 0x01]),
            None
        );
    }

    #[test]
    fn wired_presence_reports_charging_even_without_a_write_channel() {
        let device = DeviceInfo {
            path: "wired-status-only".into(),
            vid: super::ARESON_VID,
            pid: super::ARESON_WIRED_PID,
            revision: DeviceRevision::Areson,
            transport: Transport::Wired,
            product_string: None,
            manufacturer_string: None,
            serial_number: None,
            interface_number: 0,
            mi: None,
            collection: None,
            usage_page: 0x0001,
            usage: 0x0002,
            interface_role: InterfaceRole::Mouse,
            write_safe: false,
            selection_reason: String::new(),
        };
        let status = battery_status(&[device], DevicePreference::Auto);
        assert_eq!(status.state, BatteryState::Wired);
        assert_eq!(status.charging, Some(true));
    }

    #[test]
    fn wireless_only_does_not_claim_a_charging_state() {
        let device = DeviceInfo {
            path: "wireless-status-only".into(),
            vid: super::ARESON_VID,
            pid: super::ARESON_WIRELESS_PID,
            revision: DeviceRevision::Areson,
            transport: Transport::Wireless,
            product_string: None,
            manufacturer_string: None,
            serial_number: None,
            interface_number: 0,
            mi: None,
            collection: None,
            usage_page: 0x0001,
            usage: 0x0002,
            interface_role: InterfaceRole::Mouse,
            write_safe: false,
            selection_reason: String::new(),
        };
        let status = battery_status(&[device], DevicePreference::Wireless);
        assert_eq!(status.charging, None);
    }

    #[test]
    fn quantizes_to_driver_deciles() {
        assert_eq!(quantize_battery_percentage(0), 0);
        assert_eq!(quantize_battery_percentage(4), 0);
        assert_eq!(quantize_battery_percentage(5), 10);
        assert_eq!(quantize_battery_percentage(68), 70);
        assert_eq!(quantize_battery_percentage(96), 100);
        assert_eq!(quantize_battery_percentage(100), 100);
    }

    #[test]
    fn rejects_wrong_report_shape() {
        assert_eq!(
            decode_areson_battery_feature(&[0x05, 0, 2, 100, 100, 100, 102, 68]),
            None
        );
        assert_eq!(decode_areson_battery_feature(&[0x06, 0, 2, 100]), None);
        assert_eq!(
            decode_areson_battery_feature(&[0x06, 0, 2, 100, 100, 100, 102, 101]),
            None
        );
    }
}
