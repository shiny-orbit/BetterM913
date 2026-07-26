import type { ButtonAssignment, ButtonBinding, Profile, Snapshot } from "../types";

export const defaultButtonLayout = (): ButtonAssignment[] =>
  ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "MINUS", "EQUAL"].map((key, index) => ({
    button: `side${index + 1}`,
    action: `kbd:${key}`
  }));

export const defaultBindings = (): ButtonBinding[] => Array.from({ length: 12 }, (_, index) => ({
  button: `side${index + 1}`,
  label: `Button ${index + 1}`,
  hotkey: "",
  consumeHotkey: false,
  trigger: "press" as const,
  repeatIntervalMs: 100,
  cancelPrevious: true,
  actions: [{ type: "disabled" as const }]
}));

export const createDefaultProfile = (id = "default", name = "Desktop"): Profile => ({
  id,
  name,
  accent: "#8b5cf6",
  hardware: {
    pollingRate: 1000,
    dpiStages: [
      { enabled: true, value: 400, color: "#60a5fa" },
      { enabled: true, value: 800, color: "#22d3ee" },
      { enabled: true, value: 1600, color: "#a78bfa" },
      { enabled: true, value: 3200, color: "#f472b6" },
      { enabled: false, value: 6400, color: "#fb7185" }
    ],
    lighting: { mode: "breathing", color: "#8b5cf6", brightness: 72, speed: 45 }
  },
  buttonLayout: defaultButtonLayout(),
  buttons: defaultBindings()
});

export const fallbackSnapshot: Snapshot = {
  schemaVersion: 8,
  settings: {
    autoSwitchProfiles: true,
    minimizeToTray: true,
    launchAtStartup: false,
    startMinimized: false,
    hardwareAccessEnabled: false,
    language: "en",
    preferredDevice: "auto"
  },
  profiles: [createDefaultProfile()],
  rules: [],
  activeProfileId: "default",
  defaultProfileId: "default",
  appliedProfileId: null,
  devices: [],
  foregroundExecutable: null,
  battery: { state: "disconnected", percentage: null, charging: null, estimated: false },
  macroRuntimeReady: false,
  reconnectRequired: false,
  macros: []
};
