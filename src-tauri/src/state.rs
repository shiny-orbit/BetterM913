use std::path::PathBuf;

use anyhow::{bail, Result};
use parking_lot::{Mutex, RwLock};

use crate::{
    device, macro_engine,
    models::{AppData, BatteryState, BatteryStatus, DeviceInfo, Profile, Snapshot},
    storage,
};

fn signature<T: serde::Serialize>(value: &T) -> Option<String> {
    serde_json::to_string(value).ok()
}

#[derive(Debug, Default, Clone)]
pub struct AppliedHardwareState {
    pub device_key: Option<String>,
    pub buttons: Option<String>,
    pub performance: Option<String>,
    pub lighting: Option<String>,
}

impl AppliedHardwareState {
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[derive(Debug, Default)]
struct BatteryStability {
    candidate: Option<(u8, u8)>,
}

impl BatteryStability {
    fn stabilize(&mut self, previous: &BatteryStatus, next: BatteryStatus) -> BatteryStatus {
        if next.state != BatteryState::Reported || previous.state != BatteryState::Reported {
            self.candidate = None;
            return next;
        }

        let Some(previous_percentage) = previous.percentage else {
            self.candidate = None;
            return next;
        };
        let Some(next_percentage) = next.percentage else {
            self.candidate = None;
            let mut retained = next;
            retained.percentage = Some(previous_percentage);
            return retained;
        };

        if next_percentage == previous_percentage {
            self.candidate = None;
            return next;
        }

        let count = match self.candidate {
            Some((value, count)) if value == next_percentage => count.saturating_add(1),
            _ => 1,
        };
        if count < 2 {
            self.candidate = Some((next_percentage, count));
            let mut retained = next;
            retained.percentage = Some(previous_percentage);
            retained
        } else {
            self.candidate = None;
            next
        }
    }

    fn reset(&mut self) {
        self.candidate = None;
    }
}

pub struct AppState {
    pub data: RwLock<AppData>,
    pub devices: RwLock<Vec<DeviceInfo>>,
    pub foreground: RwLock<Option<String>>,
    pub battery: RwLock<BatteryStatus>,
    battery_stability: Mutex<BatteryStability>,
    pub reconnect_required: RwLock<bool>,
    pub applied_hardware: RwLock<AppliedHardwareState>,
    pub hardware_io: Mutex<()>,
    storage_io: Mutex<()>,
    path: PathBuf,
}

impl AppState {
    pub fn new(path: PathBuf, data: AppData) -> Self {
        Self {
            data: RwLock::new(data),
            devices: RwLock::new(Vec::new()),
            foreground: RwLock::new(None),
            battery: RwLock::new(BatteryStatus::disconnected()),
            battery_stability: Mutex::new(BatteryStability::default()),
            reconnect_required: RwLock::new(false),
            applied_hardware: RwLock::new(AppliedHardwareState::default()),
            hardware_io: Mutex::new(()),
            storage_io: Mutex::new(()),
            path,
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        let data = self.data.read().clone();
        Snapshot {
            schema_version: data.schema_version,
            settings: data.settings,
            profiles: data.profiles,
            rules: data.rules,
            macros: data.macros,
            active_profile_id: data.active_profile_id,
            default_profile_id: data.default_profile_id,
            applied_profile_id: data.applied_profile_id,
            devices: self.devices.read().clone(),
            foreground_executable: self.foreground.read().clone(),
            battery: self.battery.read().clone(),
            macro_runtime_ready: macro_engine::is_ready(),
            reconnect_required: *self.reconnect_required.read(),
        }
    }

    pub fn persist(&self) -> Result<()> {
        let _storage_guard = self.storage_io.lock();
        storage::save(&self.path, &self.data.read())
    }

    pub fn replace_data(&self, data: AppData) -> Result<()> {
        let normalized = storage::normalize(data)?;
        let _storage_guard = self.storage_io.lock();
        let mut current = self.data.write();
        let previous = current.clone();
        *current = normalized;
        if let Err(error) = storage::save(&self.path, &current) {
            *current = previous;
            return Err(error);
        }
        self.applied_hardware.write().clear();
        *self.reconnect_required.write() = true;
        Ok(())
    }

    pub fn activate_profile(&self, profile_id: &str) -> Result<bool> {
        let _storage_guard = self.storage_io.lock();
        let mut data = self.data.write();
        if !data.profiles.iter().any(|profile| profile.id == profile_id) {
            bail!("Unknown profile: {profile_id}");
        }
        if data.active_profile_id == profile_id {
            return Ok(false);
        }
        let previous = std::mem::replace(&mut data.active_profile_id, profile_id.to_owned());
        if let Err(error) = storage::save(&self.path, &data) {
            data.active_profile_id = previous;
            return Err(error);
        }
        Ok(true)
    }

    pub fn set_foreground(&self, executable: Option<String>) {
        *self.foreground.write() = executable;
    }

    pub fn refresh_battery(&self) {
        let _hardware_guard = self.hardware_io.lock();
        self.refresh_battery_locked();
    }

    /// Refreshes the battery while the caller already owns `hardware_io`.
    pub fn refresh_battery_locked(&self) {
        let devices = self.devices.read().clone();
        let preference = self.data.read().settings.preferred_device;
        let next = device::battery_status(&devices, preference);
        let previous = self.battery.read().clone();
        *self.battery.write() = self.battery_stability.lock().stabilize(&previous, next);
    }

    pub fn reset_battery_stability(&self) {
        self.battery_stability.lock().reset();
    }

    pub fn mark_reconnected(&self) {
        *self.reconnect_required.write() = false;
    }

    pub fn apply_sections_for(
        &self,
        device: &DeviceInfo,
        profile: &Profile,
        force: bool,
    ) -> device::ApplySections {
        if force {
            return device::ApplySections::all();
        }
        let current = self.applied_hardware.read();
        let device_key = device::device_key(device);
        if current.device_key.as_deref() != Some(device_key.as_str()) {
            return device::ApplySections::all();
        }
        device::ApplySections {
            buttons: current.buttons != signature(&profile.button_layout),
            performance: current.performance
                != signature(&(profile.hardware.polling_rate, &profile.hardware.dpi_stages)),
            lighting: current.lighting != signature(&profile.hardware.lighting),
        }
    }

    pub fn record_applied_sections(
        &self,
        device: &DeviceInfo,
        profile: &Profile,
        sections: device::ApplySections,
    ) {
        let mut current = self.applied_hardware.write();
        current.device_key = Some(device::device_key(device));
        if sections.buttons {
            current.buttons = signature(&profile.button_layout);
        }
        if sections.performance {
            current.performance =
                signature(&(profile.hardware.polling_rate, &profile.hardware.dpi_stages));
        }
        if sections.lighting {
            current.lighting = signature(&profile.hardware.lighting);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{default_profile, DeviceRevision, InterfaceRole, Transport};

    fn device() -> DeviceInfo {
        DeviceInfo {
            path: "test".into(),
            vid: 0x25a7,
            pid: 0xfa07,
            revision: DeviceRevision::Areson,
            transport: Transport::Wireless,
            product_string: None,
            manufacturer_string: None,
            serial_number: None,
            interface_number: 1,
            mi: Some(1),
            collection: Some(7),
            usage_page: 0xff02,
            usage: 2,
            interface_role: InterfaceRole::Configuration,
            write_safe: true,
            selection_reason: String::new(),
        }
    }

    #[test]
    fn unchanged_profile_produces_no_hardware_sections() {
        let temporary = std::env::temp_dir().join("m913-state-test.json");
        let state = AppState::new(temporary, AppData::default());
        let profile = default_profile();
        let config_device = device();
        assert!(!state
            .apply_sections_for(&config_device, &profile, false)
            .is_empty());
        state.record_applied_sections(
            &config_device,
            &profile,
            crate::device::ApplySections::all(),
        );
        assert!(state
            .apply_sections_for(&config_device, &profile, false)
            .is_empty());
    }

    #[test]
    fn battery_stability_ignores_a_single_led_load_spike() {
        let reported = |percentage| BatteryStatus {
            state: BatteryState::Reported,
            percentage: Some(percentage),
            charging: Some(false),
            estimated: false,
        };
        let mut stability = BatteryStability::default();
        let current = reported(80);

        assert_eq!(
            stability.stabilize(&current, reported(90)).percentage,
            Some(80)
        );
        assert_eq!(
            stability.stabilize(&current, reported(80)).percentage,
            Some(80)
        );
        assert_eq!(
            stability.stabilize(&current, reported(90)).percentage,
            Some(80)
        );
        assert_eq!(
            stability.stabilize(&current, reported(90)).percentage,
            Some(90)
        );
    }

    #[test]
    fn battery_stability_resets_when_connection_state_changes() {
        let reported = BatteryStatus {
            state: BatteryState::Reported,
            percentage: Some(80),
            charging: Some(false),
            estimated: false,
        };
        let wired = BatteryStatus {
            state: BatteryState::Wired,
            percentage: None,
            charging: Some(true),
            estimated: false,
        };
        let mut stability = BatteryStability::default();
        let _ = stability.stabilize(
            &reported,
            BatteryStatus {
                percentage: Some(90),
                ..reported.clone()
            },
        );
        assert_eq!(
            stability.stabilize(&reported, wired).state,
            BatteryState::Wired
        );
        assert_eq!(
            stability.stabilize(&reported, reported.clone()).percentage,
            Some(80)
        );
    }
}
