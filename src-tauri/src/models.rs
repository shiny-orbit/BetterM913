use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum DeviceRevision {
    Areson,
    Compx,
    Unknown,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Transport {
    Wireless,
    Wired,
    Unknown,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum DevicePreference {
    Auto,
    Wireless,
    Wired,
}

fn default_device_preference() -> DevicePreference {
    DevicePreference::Auto
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum InterfaceRole {
    Mouse,
    Configuration,
    Acknowledgement,
    Auxiliary,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub path: String,
    pub vid: u16,
    pub pid: u16,
    pub revision: DeviceRevision,
    pub transport: Transport,
    pub product_string: Option<String>,
    pub manufacturer_string: Option<String>,
    pub serial_number: Option<String>,
    pub interface_number: i32,
    pub mi: Option<u8>,
    pub collection: Option<u8>,
    pub usage_page: u16,
    pub usage: u16,
    pub interface_role: InterfaceRole,
    pub write_safe: bool,
    pub selection_reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DpiStage {
    pub enabled: bool,
    pub value: u16,
    pub color: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum LightingMode {
    Off,
    Steady,
    Breathing,
    Rainbow,
    DpiColors,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LightingSettings {
    pub mode: LightingMode,
    pub color: String,
    pub brightness: u8,
    pub speed: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HardwareSettings {
    pub polling_rate: u16,
    pub dpi_stages: Vec<DpiStage>,
    pub lighting: LightingSettings,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum MacroTrigger {
    Press,
    WhileHeld,
    Toggle,
}
fn default_macro_trigger() -> MacroTrigger {
    MacroTrigger::Press
}
fn default_repeat_interval() -> u64 {
    100
}
fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    X1,
    X2,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum MacroAction {
    KeyCombo {
        keys: Vec<String>,
    },
    Text {
        text: String,
    },
    Delay {
        milliseconds: u64,
    },
    Launch {
        executable: String,
        arguments: Vec<String>,
    },
    Profile {
        #[serde(rename = "profileId", alias = "profile_id")]
        profile_id: String,
    },
    MouseClick {
        button: MouseButton,
        clicks: u8,
    },
    MouseWheel {
        delta: i32,
        horizontal: bool,
    },
    Script {
        source: String,
    },
    Disabled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MacroPreset {
    pub id: String,
    pub name: String,
    pub actions: Vec<MacroAction>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ButtonBinding {
    pub button: String,
    pub label: String,
    #[serde(default)]
    pub hotkey: String,
    #[serde(default)]
    pub consume_hotkey: bool,
    #[serde(default = "default_macro_trigger")]
    pub trigger: MacroTrigger,
    #[serde(default = "default_repeat_interval")]
    pub repeat_interval_ms: u64,
    #[serde(default = "default_true")]
    pub cancel_previous: bool,
    pub actions: Vec<MacroAction>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ButtonAssignment {
    pub button: String,
    pub action: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub accent: String,
    pub hardware: HardwareSettings,
    #[serde(default)]
    pub button_layout: Vec<ButtonAssignment>,
    pub buttons: Vec<ButtonBinding>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum MatchKind {
    ExactPath,
    FileName,
    Contains,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationRule {
    pub id: String,
    pub executable: String,
    pub profile_id: String,
    pub match_kind: MatchKind,
    pub enabled: bool,
}

fn default_language() -> String {
    "en".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub auto_switch_profiles: bool,
    pub minimize_to_tray: bool,
    pub launch_at_startup: bool,
    pub start_minimized: bool,
    #[serde(alias = "experimentalHardwareWrites")]
    pub hardware_access_enabled: bool,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default = "default_device_preference")]
    pub preferred_device: DevicePreference,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            auto_switch_profiles: true,
            minimize_to_tray: true,
            launch_at_startup: false,
            start_minimized: false,
            hardware_access_enabled: false,
            language: default_language(),
            preferred_device: DevicePreference::Auto,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum BatteryState {
    Disconnected,
    Wired,
    Unavailable,
    Reported,
    Estimated,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BatteryStatus {
    pub state: BatteryState,
    pub percentage: Option<u8>,
    pub charging: Option<bool>,
    pub estimated: bool,
}

impl BatteryStatus {
    pub fn disconnected() -> Self {
        Self {
            state: BatteryState::Disconnected,
            percentage: None,
            charging: None,
            estimated: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppData {
    pub schema_version: u32,
    #[serde(default)]
    pub settings: AppSettings,
    pub profiles: Vec<Profile>,
    pub rules: Vec<ApplicationRule>,
    #[serde(default)]
    pub macros: Vec<MacroPreset>,
    pub active_profile_id: String,
    #[serde(default)]
    pub default_profile_id: String,
    #[serde(default)]
    pub applied_profile_id: Option<String>,
    #[serde(default, rename = "buttonLayout", skip_serializing)]
    pub legacy_button_layout: Vec<ButtonAssignment>,
    #[serde(default, rename = "buttonLayoutApplied", skip_serializing)]
    pub legacy_button_layout_applied: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub schema_version: u32,
    pub settings: AppSettings,
    pub profiles: Vec<Profile>,
    pub rules: Vec<ApplicationRule>,
    pub macros: Vec<MacroPreset>,
    pub active_profile_id: String,
    pub default_profile_id: String,
    pub applied_profile_id: Option<String>,
    pub devices: Vec<DeviceInfo>,
    pub foreground_executable: Option<String>,
    pub battery: BatteryStatus,
    pub macro_runtime_ready: bool,
    pub reconnect_required: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningApplication {
    pub executable: String,
    pub path: String,
    pub process_id: u32,
}

fn default_buttons() -> Vec<ButtonBinding> {
    (0..12)
        .map(|index| ButtonBinding {
            button: format!("side{}", index + 1),
            label: format!("Button {}", index + 1),
            hotkey: String::new(),
            consume_hotkey: false,
            trigger: MacroTrigger::Press,
            repeat_interval_ms: 100,
            cancel_previous: true,
            actions: vec![MacroAction::Disabled],
        })
        .collect()
}

pub fn default_button_layout() -> Vec<ButtonAssignment> {
    [
        "kbd:1",
        "kbd:2",
        "kbd:3",
        "kbd:4",
        "kbd:5",
        "kbd:6",
        "kbd:7",
        "kbd:8",
        "kbd:9",
        "kbd:0",
        "kbd:MINUS",
        "kbd:EQUAL",
    ]
    .into_iter()
    .enumerate()
    .map(|(index, action)| ButtonAssignment {
        button: format!("side{}", index + 1),
        action: action.into(),
    })
    .collect()
}

pub fn default_profile() -> Profile {
    Profile {
        id: "default".into(),
        name: "Desktop".into(),
        accent: "#8b5cf6".into(),
        hardware: HardwareSettings {
            polling_rate: 1000,
            dpi_stages: vec![
                DpiStage {
                    enabled: true,
                    value: 400,
                    color: "#60a5fa".into(),
                },
                DpiStage {
                    enabled: true,
                    value: 800,
                    color: "#22d3ee".into(),
                },
                DpiStage {
                    enabled: true,
                    value: 1600,
                    color: "#a78bfa".into(),
                },
                DpiStage {
                    enabled: true,
                    value: 3200,
                    color: "#f472b6".into(),
                },
                DpiStage {
                    enabled: false,
                    value: 6400,
                    color: "#fb7185".into(),
                },
            ],
            lighting: LightingSettings {
                mode: LightingMode::Breathing,
                color: "#8b5cf6".into(),
                brightness: 72,
                speed: 45,
            },
        },
        button_layout: default_button_layout(),
        buttons: default_buttons(),
    }
}

impl Default for AppData {
    fn default() -> Self {
        Self {
            schema_version: 8,
            settings: AppSettings::default(),
            profiles: vec![default_profile()],
            rules: Vec::new(),
            macros: Vec::new(),
            active_profile_id: "default".into(),
            default_profile_id: "default".into(),
            applied_profile_id: None,
            legacy_button_layout: Vec::new(),
            legacy_button_layout_applied: false,
        }
    }
}
