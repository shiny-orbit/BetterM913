use crate::models::{ButtonAssignment, DeviceRevision, HardwareSettings, LightingMode};

pub const PACKET_SIZE: usize = 17;
pub type Packet = [u8; PACKET_SIZE];

const COMPX_LAYOUT: [u8; 16] = [3, 4, 5, 6, 7, 10, 1, 0, 9, 15, 2, 8, 14, 13, 12, 11];
const SIDE_BUTTONS: [usize; 12] = [0, 1, 2, 3, 4, 5, 8, 9, 12, 13, 14, 15];

const KB_KEY_ADDR: [[u8; 2]; 16] = [
    [0x01, 0x00],
    [0x01, 0x20],
    [0x01, 0x40],
    [0x01, 0x60],
    [0x01, 0x80],
    [0x01, 0xa0],
    [0x01, 0xc0],
    [0x01, 0xe0],
    [0x02, 0x00],
    [0x02, 0x20],
    [0x02, 0x40],
    [0x02, 0x60],
    [0x02, 0x80],
    [0x02, 0xa0],
    [0x02, 0xc0],
    [0x02, 0xe0],
];

const ARESON_DEFAULT_BUTTON_MAPPING: [Packet; 8] = [
    [
        0x08, 0x07, 0x00, 0x00, 0x60, 0x08, 0x00, 0x00, 0x00, 0x55, 0x05, 0x00, 0x00, 0x50, 0x00,
        0x00, 0x34,
    ],
    [
        0x08, 0x07, 0x00, 0x00, 0x68, 0x08, 0x05, 0x00, 0x00, 0x50, 0x01, 0x08, 0x00, 0x4c, 0x00,
        0x00, 0x2c,
    ],
    [
        0x08, 0x07, 0x00, 0x00, 0x70, 0x08, 0x05, 0x00, 0x00, 0x50, 0x05, 0x00, 0x00, 0x50, 0x00,
        0x00, 0x24,
    ],
    [
        0x08, 0x07, 0x00, 0x00, 0x78, 0x08, 0x01, 0x02, 0x00, 0x52, 0x01, 0x01, 0x00, 0x53, 0x00,
        0x00, 0x1c,
    ],
    [
        0x08, 0x07, 0x00, 0x00, 0x80, 0x08, 0x05, 0x00, 0x00, 0x50, 0x05, 0x00, 0x00, 0x50, 0x00,
        0x00, 0x14,
    ],
    [
        0x08, 0x07, 0x00, 0x00, 0x88, 0x08, 0x01, 0x04, 0x00, 0x50, 0x04, 0x3a, 0x03, 0x14, 0x00,
        0x00, 0x0c,
    ],
    [
        0x08, 0x07, 0x00, 0x00, 0x90, 0x08, 0x05, 0x00, 0x00, 0x50, 0x05, 0x00, 0x00, 0x50, 0x00,
        0x00, 0x04,
    ],
    [
        0x08, 0x07, 0x00, 0x00, 0x98, 0x08, 0x05, 0x00, 0x00, 0x50, 0x05, 0x00, 0x00, 0x50, 0x00,
        0x00, 0xfc,
    ],
];

const COMPX_DEFAULT_BUTTON_MAPPING: [Packet; 8] = [
    [
        0x08, 0x07, 0x00, 0x00, 0x60, 0x08, 0x01, 0x01, 0x00, 0x53, 0x01, 0x02, 0x00, 0x52, 0x00,
        0x00, 0x00,
    ],
    [
        0x08, 0x07, 0x00, 0x00, 0x68, 0x08, 0x01, 0x04, 0x00, 0x50, 0x05, 0x00, 0x00, 0x50, 0x00,
        0x00, 0x00,
    ],
    [
        0x08, 0x07, 0x00, 0x00, 0x70, 0x08, 0x05, 0x00, 0x00, 0x50, 0x05, 0x00, 0x00, 0x50, 0x00,
        0x00, 0x00,
    ],
    [
        0x08, 0x07, 0x00, 0x00, 0x78, 0x08, 0x05, 0x00, 0x00, 0x50, 0x05, 0x00, 0x00, 0x50, 0x00,
        0x00, 0x00,
    ],
    [
        0x08, 0x07, 0x00, 0x00, 0x80, 0x08, 0x05, 0x00, 0x00, 0x50, 0x05, 0x00, 0x00, 0x50, 0x00,
        0x00, 0x00,
    ],
    [
        0x08, 0x07, 0x00, 0x00, 0x88, 0x08, 0x05, 0x00, 0x00, 0x50, 0x05, 0x00, 0x00, 0x50, 0x00,
        0x00, 0x00,
    ],
    [
        0x08, 0x07, 0x00, 0x00, 0x90, 0x08, 0x05, 0x00, 0x00, 0x50, 0x05, 0x00, 0x00, 0x50, 0x00,
        0x00, 0x00,
    ],
    [
        0x08, 0x07, 0x00, 0x00, 0x98, 0x08, 0x05, 0x00, 0x00, 0x50, 0x05, 0x00, 0x00, 0x50, 0x00,
        0x00, 0x00,
    ],
];

pub(crate) fn compute_host_checksum(packet: &Packet) -> u8 {
    let sum = packet[..PACKET_SIZE - 1]
        .iter()
        .fold(0u8, |acc, value| acc.wrapping_add(*value));
    0x55u8.wrapping_sub(sum)
}

fn finalize(mut packet: Packet) -> Packet {
    packet[PACKET_SIZE - 1] = compute_host_checksum(&packet);
    packet
}

#[derive(Debug)]
struct KeyboardAssignment {
    modifiers: u8,
    keys: Vec<u8>,
}

pub fn canonicalize_button_action(action: &str) -> Result<String, String> {
    let trimmed = action.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("disabled") {
        return Ok("disabled".into());
    }

    let lower = trimmed.to_ascii_lowercase();
    if direct_button_action(&lower).is_some() || media_action(&lower).is_some() {
        return Ok(lower);
    }

    let keyboard_source = if let Some(value) = trimmed
        .strip_prefix("kbd:")
        .or_else(|| trimmed.strip_prefix("KBD:"))
    {
        value.to_string()
    } else if let Some(value) = lower.strip_prefix("key-") {
        value.to_string()
    } else if lower.starts_with('f') && lower[1..].parse::<u8>().is_ok() {
        lower
    } else {
        trimmed.to_string()
    };

    let mut modifiers = Vec::new();
    let mut keys = Vec::new();
    for raw in keyboard_source.split('+') {
        let token = normalize_key_token(raw);
        if token.is_empty() {
            continue;
        }
        if modifier_bit(&token).is_some() {
            if !modifiers.contains(&token) {
                modifiers.push(token);
            }
        } else if key_usage(&token).is_some() {
            if !keys.contains(&token) {
                keys.push(token);
            }
        } else {
            return Err(format!("Unsupported keyboard key: {raw}"));
        }
    }

    if modifiers.is_empty() && keys.is_empty() {
        return Err("Die Tastaturbelegung ist leer.".into());
    }

    let modifier_order = [
        "CTRL", "SHIFT", "ALT", "WIN", "LCTRL", "LSHIFT", "LALT", "LWIN", "RCTRL", "RSHIFT",
        "RALT", "RWIN",
    ];
    modifiers.sort_by_key(|value| {
        modifier_order
            .iter()
            .position(|item| *item == value.as_str())
            .unwrap_or(usize::MAX)
    });
    let combined = modifiers
        .into_iter()
        .chain(keys)
        .collect::<Vec<_>>()
        .join("+");
    let canonical = format!("kbd:{combined}");
    parse_keyboard_assignment(&canonical)?;
    Ok(canonical)
}

fn normalize_key_token(raw: &str) -> String {
    let token = raw.trim().to_ascii_uppercase().replace(' ', "");
    match token.as_str() {
        "CTRL" | "CONTROL" | "CTL" => "CTRL".into(),
        // Keep the unqualified modifier on the left side. The device stores
        // the modifier byte using the USB HID convention; spelling this out
        // prevents a later Windows input layer from choosing a right key.
        "SHIFT" | "LSHIFT" => "LSHIFT".into(),
        "ALT" => "ALT".into(),
        "WIN" | "WINDOWS" | "META" | "SUPER" => "WIN".into(),
        "RETURN" => "ENTER".into(),
        "ESC" => "ESCAPE".into(),
        "DEL" => "DELETE".into(),
        "INS" => "INSERT".into(),
        "PGUP" => "PAGEUP".into(),
        "PGDN" => "PAGEDOWN".into(),
        "-" => "MINUS".into(),
        "=" => "EQUAL".into(),
        "," => "COMMA".into(),
        "." => "PERIOD".into(),
        "/" => "SLASH".into(),
        "\\" => "BACKSLASH".into(),
        ";" => "SEMICOLON".into(),
        "'" => "QUOTE".into(),
        "[" => "LBRACKET".into(),
        "]" => "RBRACKET".into(),
        "`" => "GRAVE".into(),
        _ => token,
    }
}

fn modifier_bit(token: &str) -> Option<u8> {
    Some(match token {
        "CTRL" | "LCTRL" => 0x01,
        "SHIFT" | "LSHIFT" => 0x02,
        "ALT" | "LALT" => 0x04,
        "WIN" | "LWIN" => 0x08,
        "RCTRL" => 0x10,
        "RSHIFT" => 0x20,
        "RALT" => 0x40,
        "RWIN" => 0x80,
        _ => return None,
    })
}

fn key_usage(token: &str) -> Option<u8> {
    if token.len() == 1 {
        let byte = token.as_bytes()[0];
        if byte.is_ascii_uppercase() {
            return Some(0x04 + byte - b'A');
        }
        if byte.is_ascii_digit() {
            return Some(if byte == b'0' {
                0x27
            } else {
                0x1e + byte - b'1'
            });
        }
    }
    if let Some(number) = token
        .strip_prefix('F')
        .and_then(|value| value.parse::<u8>().ok())
    {
        return match number {
            1..=12 => Some(0x3a + number - 1),
            13..=24 => Some(0x68 + number - 13),
            _ => None,
        };
    }
    if let Some(number) = token
        .strip_prefix("NUM")
        .and_then(|value| value.parse::<u8>().ok())
    {
        return match number {
            0 => Some(0x62),
            1..=9 => Some(0x59 + number - 1),
            _ => None,
        };
    }
    Some(match token {
        "ENTER" => 0x28,
        "ESCAPE" => 0x29,
        "BACKSPACE" => 0x2a,
        "TAB" => 0x2b,
        "SPACE" => 0x2c,
        "MINUS" => 0x2d,
        "EQUAL" => 0x2e,
        "LBRACKET" => 0x2f,
        "RBRACKET" => 0x30,
        "BACKSLASH" => 0x31,
        "SEMICOLON" => 0x33,
        "QUOTE" => 0x34,
        "GRAVE" => 0x35,
        "COMMA" => 0x36,
        "PERIOD" => 0x37,
        "SLASH" => 0x38,
        "CAPSLOCK" => 0x39,
        "PRINTSCREEN" => 0x46,
        "SCROLLLOCK" => 0x47,
        "PAUSE" => 0x48,
        "INSERT" => 0x49,
        "HOME" => 0x4a,
        "PAGEUP" => 0x4b,
        "DELETE" => 0x4c,
        "END" => 0x4d,
        "PAGEDOWN" => 0x4e,
        "RIGHT" => 0x4f,
        "LEFT" => 0x50,
        "DOWN" => 0x51,
        "UP" => 0x52,
        "NUMLOCK" => 0x53,
        "NUMDIVIDE" => 0x54,
        "NUMMULTIPLY" => 0x55,
        "NUMMINUS" => 0x56,
        "NUMPLUS" => 0x57,
        "NUMENTER" => 0x58,
        "NUMPERIOD" => 0x63,
        "MENU" => 0x65,
        _ => return None,
    })
}

fn parse_keyboard_assignment(action: &str) -> Result<KeyboardAssignment, String> {
    let value = action
        .strip_prefix("kbd:")
        .ok_or_else(|| "Internal error: missing kbd: prefix.".to_string())?;
    let mut modifiers = 0u8;
    let mut keys = Vec::new();
    for token in value.split('+').filter(|token| !token.is_empty()) {
        if let Some(bit) = modifier_bit(token) {
            modifiers |= bit;
        } else if let Some(usage) = key_usage(token) {
            if !keys.contains(&usage) {
                keys.push(usage);
            }
        } else {
            return Err(format!("Unsupported keyboard key: {token}"));
        }
    }
    if modifiers == 0 && keys.is_empty() {
        return Err("Die Tastaturbelegung ist leer.".into());
    }
    Ok(KeyboardAssignment { modifiers, keys })
}

fn memory_write_packets(protocol_index: usize, data: &[u8]) -> Result<Vec<Packet>, String> {
    if data.len() > 32 {
        return Err(format!(
            "The shortcut requires {} bytes; the mouse provides at most 32 bytes per button.",
            data.len()
        ));
    }
    let [address_hi, address_lo] = KB_KEY_ADDR[protocol_index];
    let base = u16::from_be_bytes([address_hi, address_lo]);
    let mut packets = Vec::new();
    let mut offset = 0usize;
    while offset < data.len() {
        let length = (data.len() - offset).min(10);
        let address = base.wrapping_add(offset as u16);
        let mut packet = [0u8; PACKET_SIZE];
        packet[0] = 0x08;
        packet[1] = 0x07;
        packet[3] = (address >> 8) as u8;
        packet[4] = address as u8;
        packet[5] = length as u8;
        packet[6..6 + length].copy_from_slice(&data[offset..offset + length]);
        packets.push(finalize(packet));
        offset += length;
    }
    Ok(packets)
}

fn keyboard_packets(
    protocol_index: usize,
    assignment: &KeyboardAssignment,
) -> Result<Vec<Packet>, String> {
    let mut events = Vec::new();
    // USB HID modifier byte: LCtrl, LShift, LAlt, LGui, RCtrl, RShift,
    // RAlt, RGui. Do not collapse left and right modifiers into one value.
    let modifier_bits = [0x01u8, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80];
    for bit in modifier_bits {
        if assignment.modifiers & bit != 0 {
            events.extend_from_slice(&[0x80, bit, 0x00]);
        }
    }
    for key in &assignment.keys {
        events.extend_from_slice(&[0x81, *key, 0x00]);
    }
    for bit in modifier_bits {
        if assignment.modifiers & bit != 0 {
            events.extend_from_slice(&[0x40, bit, 0x00]);
        }
    }
    for key in assignment.keys.iter().rev() {
        events.extend_from_slice(&[0x41, *key, 0x00]);
    }

    let count = (events.len() / 3) as u8;
    let sum = events
        .iter()
        .fold(count, |acc, value| acc.wrapping_add(*value));
    let mut data = Vec::with_capacity(events.len() + 2);
    data.push(count);
    data.extend(events);
    data.push(0x55u8.wrapping_sub(sum));
    memory_write_packets(protocol_index, &data)
}

fn media_action(action: &str) -> Option<(u8, u8, u8)> {
    Some(match action {
        "media-play-pause" => (0x00, 0xcd, 0x00),
        "media-next" => (0x00, 0xb5, 0x00),
        "media-previous" => (0x00, 0xb6, 0x00),
        "media-stop" => (0x00, 0xb7, 0x00),
        "media-volume-up" => (0x00, 0xe9, 0x00),
        "media-volume-down" => (0x00, 0xea, 0x00),
        "media-mute" => (0x00, 0xe2, 0x00),
        "media-calculator" => (0x01, 0x92, 0x01),
        "media-browser-back" => (0x02, 0x24, 0x02),
        "media-browser-forward" => (0x02, 0x25, 0x02),
        "media-browser-refresh" => (0x02, 0x27, 0x02),
        _ => return None,
    })
}

fn media_packets(
    protocol_index: usize,
    extra: u8,
    code: u8,
    extra2: u8,
) -> Result<Vec<Packet>, String> {
    let sum = 0x02u8
        .wrapping_add(0x82)
        .wrapping_add(code)
        .wrapping_add(extra)
        .wrapping_add(0x42)
        .wrapping_add(code)
        .wrapping_add(extra2);
    memory_write_packets(
        protocol_index,
        &[
            0x02,
            0x82,
            code,
            extra,
            0x42,
            code,
            extra2,
            0x55u8.wrapping_sub(sum),
        ],
    )
}

/// Builds the complete physical side-button layout.
///
/// Every keyboard assignment is stored directly in the mouse. F13–F24 are
/// ordinary keyboard usages and are never implicitly reserved by BetterM913.
pub fn build_button_layout(
    revision: DeviceRevision,
    assignments: &[ButtonAssignment],
) -> Result<Vec<Packet>, String> {
    if assignments.len() != 12 {
        return Err("Exactly twelve side-button assignments are required.".into());
    }

    let mut mappings = match revision {
        DeviceRevision::Compx => COMPX_DEFAULT_BUTTON_MAPPING,
        DeviceRevision::Areson | DeviceRevision::Unknown => ARESON_DEFAULT_BUTTON_MAPPING,
    };
    let layout = match revision {
        DeviceRevision::Compx => Some(&COMPX_LAYOUT),
        DeviceRevision::Areson | DeviceRevision::Unknown => None,
    };

    let mut packets = Vec::new();
    for (offset, assignment) in assignments.iter().enumerate() {
        let expected_button = format!("side{}", offset + 1);
        if assignment.button != expected_button {
            return Err(format!(
                "Button layout entry {} must target {expected_button}, got {}.",
                offset + 1,
                assignment.button
            ));
        }

        let button_index = SIDE_BUTTONS[offset];
        let protocol_index = layout.map_or(button_index, |value| value[button_index] as usize);
        let packet_index = protocol_index / 2;
        let action_offset = if protocol_index % 2 == 0 { 6 } else { 10 };
        let action = canonicalize_button_action(&assignment.action)?;

        if let Some(bytes) = direct_button_action(&action) {
            mappings[packet_index][action_offset..action_offset + 4].copy_from_slice(&bytes);
        } else if let Some((extra, code, extra2)) = media_action(&action) {
            packets.extend(media_packets(protocol_index, extra, code, extra2)?);
            mappings[packet_index][action_offset..action_offset + 4]
                .copy_from_slice(&[0x05, 0x00, 0x00, 0x50]);
        } else if action.starts_with("kbd:") {
            let keyboard = parse_keyboard_assignment(&action)?;
            packets.extend(keyboard_packets(protocol_index, &keyboard)?);
            mappings[packet_index][action_offset..action_offset + 4]
                .copy_from_slice(&[0x05, 0x00, 0x00, 0x50]);
        } else {
            return Err(format!(
                "Unsupported side-button action: {}",
                assignment.action
            ));
        }
    }

    packets.extend(mappings.into_iter().map(finalize));
    Ok(packets)
}

fn direct_button_action(action: &str) -> Option<[u8; 4]> {
    Some(match action {
        "disabled" => [0x00, 0x00, 0x00, 0x55],
        "mouse-left" => [0x01, 0x01, 0x00, 0x53],
        "mouse-right" => [0x01, 0x02, 0x00, 0x52],
        "mouse-middle" => [0x01, 0x04, 0x00, 0x50],
        "mouse-back" => [0x01, 0x08, 0x00, 0x4c],
        "mouse-forward" => [0x01, 0x10, 0x00, 0x44],
        "dpi-down" => [0x02, 0x03, 0x00, 0x50],
        "dpi-up" => [0x02, 0x02, 0x00, 0x51],
        "dpi-cycle" => [0x02, 0x01, 0x00, 0x52],
        "rgb-toggle" => [0x08, 0x00, 0x00, 0x4d],
        _ => return None,
    })
}

// Supported Areson DPI values. The table is intentionally discrete because
// arbitrary values would generate invalid device data.
const DPI_TABLE: &[(u16, u8)] = &[
    (100, 0x00),
    (200, 0x02),
    (300, 0x03),
    (400, 0x04),
    (500, 0x05),
    (600, 0x06),
    (700, 0x07),
    (800, 0x09),
    (900, 0x0a),
    (1000, 0x0b),
    (1100, 0x0c),
    (1200, 0x0d),
    (1300, 0x0e),
    (1400, 0x10),
    (1500, 0x11),
    (1600, 0x12),
    (1700, 0x13),
    (1800, 0x14),
    (1900, 0x16),
    (2000, 0x17),
    (2100, 0x18),
    (2200, 0x19),
    (2300, 0x1a),
    (2400, 0x1b),
    (2500, 0x1d),
    (2600, 0x1e),
    (2700, 0x1f),
    (2800, 0x20),
    (2900, 0x21),
    (3000, 0x23),
    (3200, 0x26),
    (3600, 0x2a),
    (4000, 0x2f),
    (4800, 0x39),
    (5000, 0x3b),
    (5500, 0x41),
    (6000, 0x47),
    (6400, 0x4c),
    (6600, 0x4f),
    (7000, 0x53),
    (7200, 0x56),
    (7300, 0x57),
    (7400, 0x58),
    (7500, 0x59),
    (8000, 0x5f),
    (8500, 0x65),
    (9000, 0x6b),
    (9600, 0x73),
    (10000, 0x77),
    (11000, 0x83),
    (12000, 0x8f),
    (13000, 0x9b),
    (14000, 0xa7),
    (15000, 0xb3),
    (16000, 0xbd),
];

const ARESON_DPI_TEMPLATE: [Packet; 4] = [
    [
        0x08, 0x07, 0x00, 0x00, 0x0c, 0x08, 0x00, 0x00, 0x00, 0x55, 0x02, 0x02, 0x00, 0x51, 0x00,
        0x00, 0x88,
    ],
    [
        0x08, 0x07, 0x00, 0x00, 0x14, 0x08, 0x03, 0x03, 0x00, 0x4f, 0x04, 0x04, 0x00, 0x4d, 0x00,
        0x00, 0x80,
    ],
    [
        0x08, 0x07, 0x00, 0x00, 0x1c, 0x04, 0x05, 0x05, 0x00, 0x4b, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0xd1,
    ],
    [
        0x08, 0x07, 0x00, 0x00, 0x02, 0x02, 0x05, 0x50, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0xed,
    ],
];

const ARESON_DPI_TRAILER: [Packet; 3] = [
    [
        0x08, 0x07, 0x00, 0x00, 0x2c, 0x08, 0xff, 0x00, 0x00, 0x56, 0x00, 0x00, 0xff, 0x56, 0x00,
        0x00, 0x68,
    ],
    [
        0x08, 0x07, 0x00, 0x00, 0x34, 0x08, 0x00, 0xff, 0x00, 0x56, 0xff, 0xff, 0x00, 0x57, 0x00,
        0x00, 0x60,
    ],
    [
        0x08, 0x07, 0x00, 0x00, 0x3c, 0x04, 0xff, 0x55, 0x7d, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0xb1,
    ],
];

fn active_stage_count(settings: &HardwareSettings) -> Result<u8, String> {
    if settings.dpi_stages.len() != 5 {
        return Err("Exactly five DPI stages are required.".into());
    }
    if !settings.dpi_stages[0].enabled {
        return Err("DPI stage 1 cannot be disabled.".into());
    }

    let mut disabled_seen = false;
    let mut count = 0u8;
    for stage in &settings.dpi_stages {
        if !stage.enabled {
            disabled_seen = true;
        } else if disabled_seen {
            return Err("Active DPI stages must start at stage 1 without gaps.".into());
        } else {
            count += 1;
        }
    }
    Ok(count)
}

fn parse_rgb(color: &str) -> Result<(u8, u8, u8), String> {
    let hex = color.strip_prefix('#').unwrap_or(color);
    if hex.len() != 6 {
        return Err(format!("Invalid RGB color: {color}"));
    }
    let value = u32::from_str_radix(hex, 16).map_err(|_| format!("Invalid RGB color: {color}"))?;
    Ok(((value >> 16) as u8, (value >> 8) as u8, value as u8))
}

fn percentage_byte(value: u8) -> u8 {
    ((value.min(100) as u16 * 255) / 100) as u8
}

fn areson_dpi_packets(settings: &HardwareSettings) -> Result<Vec<Packet>, String> {
    let count = active_stage_count(settings)?;
    let mut packets = ARESON_DPI_TEMPLATE;

    for (index, stage) in settings.dpi_stages.iter().enumerate() {
        let code = DPI_TABLE
            .iter()
            .find_map(|(dpi, code)| (*dpi == stage.value).then_some(*code))
            .ok_or_else(|| {
                format!(
                    "DPI {} is not supported by this M913 revision.",
                    stage.value
                )
            })?;
        let (packet_index, offset) = match index {
            0 => (0, 6),
            1 => (0, 10),
            2 => (1, 6),
            3 => (1, 10),
            4 => (2, 6),
            _ => unreachable!(),
        };
        packets[packet_index][offset] = code;
        packets[packet_index][offset + 1] = code;
        packets[packet_index][offset + 2] = 0x00;
        packets[packet_index][offset + 3] = 0x55u8.wrapping_sub(code.wrapping_mul(2));
    }

    packets[3][6] = count;
    packets[3][7] = 0x55u8.wrapping_sub(count);
    let mut result: Vec<_> = packets.into_iter().map(finalize).collect();
    result.extend(ARESON_DPI_TRAILER);
    Ok(result)
}

fn compx_packet(address: u8, length: u8, payload: [u8; 4]) -> Packet {
    finalize([
        0x08, 0x07, 0x00, 0x00, address, length, payload[0], payload[1], payload[2], payload[3],
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ])
}

fn compx_dpi_packets(settings: &HardwareSettings) -> Result<Vec<Packet>, String> {
    let count = active_stage_count(settings)?;
    let mut result = Vec::with_capacity(6);
    for (index, stage) in settings.dpi_stages.iter().enumerate() {
        if !(50..=12_750).contains(&stage.value) || stage.value % 50 != 0 {
            return Err(format!(
                "Compx DPI {} must be between 50 and 12750 and divisible by 50.",
                stage.value
            ));
        }
        let code = (stage.value / 50 - 1) as u8;
        let address = 0x0c + index as u8 * 0x04;
        result.push(compx_packet(
            address,
            0x04,
            [code, code, 0x00, 0x55u8.wrapping_sub(code.wrapping_mul(2))],
        ));
    }
    result.push(compx_packet(
        0x02,
        0x02,
        [count, 0x55u8.wrapping_sub(count), 0x00, 0x00],
    ));
    Ok(result)
}

fn polling_packet(hz: u16) -> Result<Packet, String> {
    let code = match hz {
        1000 => 0x01,
        500 => 0x02,
        250 => 0x04,
        125 => 0x08,
        _ => return Err(format!("Unsupported polling rate: {hz}")),
    };
    Ok(finalize([
        0x08,
        0x07,
        0x00,
        0x00,
        0x00,
        0x02,
        code,
        0x55u8.wrapping_sub(code),
        0x00,
        0x00,
        0x00,
        0x00,
        0x00,
        0x00,
        0x00,
        0x00,
        0x00,
    ]))
}

fn areson_lighting_packets(settings: &HardwareSettings) -> Result<Vec<Packet>, String> {
    let lighting = &settings.lighting;
    let (r, g, b) = parse_rgb(&lighting.color)?;
    let brightness = percentage_byte(lighting.brightness);
    let color_sum = r.wrapping_add(g).wrapping_add(b);

    match lighting.mode {
        LightingMode::Off => Ok(vec![finalize([
            0x08, 0x07, 0x00, 0x00, 0x58, 0x02, 0x00, 0x55, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00,
        ])]),
        LightingMode::Steady | LightingMode::Breathing => {
            let mode = if matches!(lighting.mode, LightingMode::Steady) {
                0x01
            } else {
                0x02
            };
            let main = finalize([
                0x08,
                0x07,
                0x00,
                0x00,
                0x54,
                0x08,
                r,
                g,
                b,
                0x55u8.wrapping_sub(color_sum),
                mode,
                0x55u8.wrapping_sub(mode),
                brightness,
                0x55u8.wrapping_sub(brightness),
                0x00,
                0x00,
                0x00,
            ]);
            if matches!(lighting.mode, LightingMode::Steady) {
                Ok(vec![main])
            } else {
                let speed = 1 + ((lighting.speed.min(100) as u16 * 4) / 100) as u8;
                Ok(vec![
                    main,
                    finalize([
                        0x08,
                        0x07,
                        0x00,
                        0x00,
                        0x5c,
                        0x02,
                        speed,
                        0x55u8.wrapping_sub(speed),
                        0x00,
                        0x00,
                        0x00,
                        0x00,
                        0x00,
                        0x00,
                        0x00,
                        0x00,
                        0x00,
                    ]),
                ])
            }
        }
        LightingMode::Rainbow => Ok(vec![
            finalize([
                0x08, 0x07, 0x00, 0x00, 0x54, 0x08, 0xff, 0x00, 0xff, 0x57, 0x03, 0x52, 0x80, 0xd5,
                0x00, 0x00, 0x00,
            ]),
            finalize([
                0x08, 0x07, 0x00, 0x00, 0x5c, 0x02, 0x03, 0x52, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
                0x00, 0x00, 0x00,
            ]),
        ]),
        LightingMode::DpiColors => {
            Err("This M913 revision does not support a separate color per DPI stage.".into())
        }
    }
}

fn compx_lighting_packets(settings: &HardwareSettings) -> Result<Vec<Packet>, String> {
    let count = active_stage_count(settings)? as usize;
    let mut packets = Vec::with_capacity(count);
    for (index, stage) in settings.dpi_stages.iter().take(count).enumerate() {
        let color = match settings.lighting.mode {
            LightingMode::Off => "#000000",
            LightingMode::DpiColors => stage.color.as_str(),
            LightingMode::Steady => settings.lighting.color.as_str(),
            LightingMode::Breathing | LightingMode::Rainbow => {
                return Err("This M913 revision supports static colors only.".into());
            }
        };
        let (r, g, b) = parse_rgb(color)?;
        let inner = 0x55u8.wrapping_sub(r.wrapping_add(g).wrapping_add(b));
        packets.push(compx_packet(
            0x2c + index as u8 * 0x04,
            0x04,
            [r, g, b, inner],
        ));
    }
    Ok(packets)
}

pub fn build_performance_profile(
    revision: DeviceRevision,
    settings: &HardwareSettings,
) -> Result<Vec<Packet>, String> {
    let mut packets = match revision {
        DeviceRevision::Areson | DeviceRevision::Unknown => areson_dpi_packets(settings)?,
        DeviceRevision::Compx => compx_dpi_packets(settings)?,
    };
    packets.push(polling_packet(settings.polling_rate)?);
    Ok(packets)
}

pub fn build_lighting_profile(
    revision: DeviceRevision,
    settings: &HardwareSettings,
) -> Result<Vec<Packet>, String> {
    match revision {
        DeviceRevision::Areson | DeviceRevision::Unknown => areson_lighting_packets(settings),
        DeviceRevision::Compx => compx_lighting_packets(settings),
    }
}

pub fn areson_dpi_values() -> Vec<u16> {
    DPI_TABLE.iter().map(|(dpi, _)| *dpi).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn function_key_layout() -> Vec<ButtonAssignment> {
        (0..12)
            .map(|index| ButtonAssignment {
                button: format!("side{}", index + 1),
                action: format!("kbd:F{}", index + 13),
            })
            .collect()
    }

    #[test]
    fn checksum_matches_known_mapping_packet() {
        let packet = ARESON_DEFAULT_BUTTON_MAPPING[0];
        assert_eq!(compute_host_checksum(&packet), 0x34);
    }

    #[test]
    fn f13_to_f24_layout_contains_keyboard_and_mapping_packets() {
        let layout = function_key_layout();
        let packets = build_button_layout(DeviceRevision::Areson, &layout).unwrap();
        assert_eq!(packets.len(), 20);
        assert_eq!(packets[0][8], 0x68);
        assert_eq!(packets[11][8], 0x73);
        assert!(packets
            .iter()
            .all(|packet| packet[16] == compute_host_checksum(packet)));
    }

    #[test]
    fn direct_only_layout_needs_no_keyboard_sub_packets() {
        let layout = (0..12)
            .map(|index| ButtonAssignment {
                button: format!("side{}", index + 1),
                action: "disabled".into(),
            })
            .collect::<Vec<_>>();
        let packets = build_button_layout(DeviceRevision::Areson, &layout).unwrap();
        assert_eq!(packets.len(), 8);
    }

    #[test]
    fn duplicate_keyboard_keys_are_valid_direct_assignments() {
        let mut layout = crate::models::default_button_layout();
        layout[0].action = "kbd:F23".into();
        layout[1].action = "kbd:F23".into();
        assert!(build_button_layout(DeviceRevision::Areson, &layout).is_ok());
    }

    #[test]
    fn modifier_combination_uses_contiguous_keyboard_memory_packets() {
        let mut layout = crate::models::default_button_layout();
        layout[0].action = "kbd:CTRL+SHIFT+F24".into();
        let packets = build_button_layout(DeviceRevision::Areson, &layout).unwrap();
        assert!(packets.len() > 20);
        assert_eq!(packets[0][3], 0x01);
        assert_eq!(packets[0][4], 0x00);
    }

    #[test]
    fn unqualified_shift_is_canonicalized_to_left_shift() {
        assert_eq!(
            canonicalize_button_action("kbd:CTRL+SHIFT+M").unwrap(),
            "kbd:CTRL+LSHIFT+M"
        );
    }

    #[test]
    fn ctrl_shift_m_uses_left_shift_hid_bit() {
        let mut layout = crate::models::default_button_layout();
        layout[0].action = "kbd:CTRL+SHIFT+M".into();
        let packets = build_button_layout(DeviceRevision::Areson, &layout).unwrap();

        // The first three events are LCtrl down, LShift down and M down.
        assert_eq!(
            &packets[0][6..16],
            &[6, 0x80, 0x01, 0, 0x80, 0x02, 0, 0x81, 0x10, 0]
        );
        // The remaining events are LCtrl up, LShift up and M up.
        assert_eq!(
            &packets[1][6..15],
            &[0x40, 0x01, 0, 0x40, 0x02, 0, 0x41, 0x10, 0]
        );
        assert_eq!(packets[1][3], 0x01);
        assert_eq!(packets[1][4], 0x0a);
    }

    #[test]
    fn compx_layout_keeps_left_and_right_click_defaults() {
        let layout = function_key_layout();
        let packets = build_button_layout(DeviceRevision::Compx, &layout).unwrap();
        let first_mapping = packets[12];
        assert_eq!(&first_mapping[6..10], &[0x01, 0x01, 0x00, 0x53]);
        assert_eq!(&first_mapping[10..14], &[0x01, 0x02, 0x00, 0x52]);
    }

    #[test]
    fn polling_packets_match_known_codes() {
        assert_eq!(polling_packet(1000).unwrap()[6], 0x01);
        assert_eq!(polling_packet(125).unwrap()[6], 0x08);
    }

    #[test]
    fn color_parser_accepts_css_hex() {
        assert_eq!(parse_rgb("#8b5cf6").unwrap(), (0x8b, 0x5c, 0xf6));
    }

    #[test]
    fn areson_off_packet_uses_the_vendor_driver_marker() {
        let mut settings = crate::models::default_profile().hardware;
        settings.lighting.mode = LightingMode::Off;
        let packet = build_lighting_profile(DeviceRevision::Areson, &settings)
            .unwrap()
            .remove(0);

        assert_eq!(
            &packet[..8],
            &[0x08, 0x07, 0x00, 0x00, 0x58, 0x02, 0x00, 0x55]
        );
        assert_eq!(packet[16], compute_host_checksum(&packet));
    }
}
