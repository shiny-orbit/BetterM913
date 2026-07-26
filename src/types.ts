export type DeviceRevision = "areson" | "compx" | "unknown";
export type Transport = "wireless" | "wired" | "unknown";
export type DevicePreference = "auto" | "wireless" | "wired";
export type InterfaceRole = "mouse" | "configuration" | "acknowledgement" | "auxiliary" | "unknown";
export type LightingMode = "off" | "steady" | "breathing" | "rainbow" | "dpi-colors";
export type MatchKind = "exact-path" | "file-name" | "contains";
export type MacroTrigger = "press" | "while-held" | "toggle";
export type MouseButton = "left" | "right" | "middle" | "x1" | "x2";
export type BatteryState = "disconnected" | "wired" | "unavailable" | "reported" | "estimated";

export interface DeviceInfo {
  path: string;
  vid: number;
  pid: number;
  revision: DeviceRevision;
  transport: Transport;
  productString?: string | null;
  manufacturerString?: string | null;
  serialNumber?: string | null;
  interfaceNumber: number;
  mi?: number | null;
  collection?: number | null;
  usagePage: number;
  usage: number;
  interfaceRole: InterfaceRole;
  writeSafe: boolean;
  selectionReason: string;
}

export interface DpiStage { enabled: boolean; value: number; color: string; }
export interface LightingSettings { mode: LightingMode; color: string; brightness: number; speed: number; }
export interface HardwareSettings { pollingRate: 125 | 250 | 500 | 1000; dpiStages: DpiStage[]; lighting: LightingSettings; }

export type MacroAction =
  | { type: "key-combo"; keys: string[] }
  | { type: "text"; text: string }
  | { type: "delay"; milliseconds: number }
  | { type: "launch"; executable: string; arguments: string[] }
  | { type: "profile"; profileId: string }
  | { type: "mouse-click"; button: MouseButton; clicks: number }
  | { type: "mouse-wheel"; delta: number; horizontal: boolean }
  | { type: "script"; source: string }
  | { type: "disabled" };

export interface MacroPreset { id: string; name: string; actions: MacroAction[]; }

export interface ButtonBinding {
  button: string;
  label: string;
  hotkey: string;
  consumeHotkey: boolean;
  trigger: MacroTrigger;
  repeatIntervalMs: number;
  cancelPrevious: boolean;
  actions: MacroAction[];
}

export interface ButtonAssignment { button: string; action: string; }
export interface Profile { id: string; name: string; accent: string; hardware: HardwareSettings; buttonLayout: ButtonAssignment[]; buttons: ButtonBinding[]; }
export interface ApplicationRule { id: string; executable: string; profileId: string; matchKind: MatchKind; enabled: boolean; }
export interface AppSettings {
  autoSwitchProfiles: boolean;
  minimizeToTray: boolean;
  launchAtStartup: boolean;
  startMinimized: boolean;
  hardwareAccessEnabled: boolean;
  language: string;
  preferredDevice: DevicePreference;
}
export interface BatteryStatus { state: BatteryState; percentage?: number | null; charging?: boolean | null; estimated: boolean; }
export interface Snapshot {
  schemaVersion: number;
  settings: AppSettings;
  profiles: Profile[];
  rules: ApplicationRule[];
  activeProfileId: string;
  defaultProfileId: string;
  appliedProfileId?: string | null;
  devices: DeviceInfo[];
  foregroundExecutable?: string | null;
  battery: BatteryStatus;
  macroRuntimeReady: boolean;
  reconnectRequired: boolean;
  macros: MacroPreset[];
}
export interface RunningApplication { executable: string; path: string; processId: number; }
