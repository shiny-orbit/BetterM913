import { invoke } from "@tauri-apps/api/core";
import type {
  ApplicationRule,
  AppSettings,
  MacroAction,
  MacroPreset,
  Profile,
  RunningApplication,
  Snapshot
} from "../types";
import { fallbackSnapshot } from "./defaults";

const inTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
const fallback = () => structuredClone(fallbackSnapshot);

export async function getSnapshot(): Promise<Snapshot> {
  return inTauri() ? invoke<Snapshot>("get_snapshot") : fallback();
}

export async function saveProfile(profile: Profile): Promise<Snapshot> {
  if (!inTauri()) {
    const next = fallback();
    next.profiles = next.profiles.some((item) => item.id === profile.id)
      ? next.profiles.map((item) => item.id === profile.id ? profile : item)
      : [...next.profiles, profile];
    return next;
  }
  return invoke<Snapshot>("save_profile", { profile });
}

export async function deleteProfile(profileId: string): Promise<Snapshot> {
  return inTauri() ? invoke<Snapshot>("delete_profile", { profileId }) : fallback();
}

export async function saveMacro(macro: MacroPreset): Promise<Snapshot> {
  if (!inTauri()) {
    const next = fallback();
    const existing = next.macros.findIndex((item) => item.id === macro.id);
    if (existing >= 0) next.macros[existing] = macro;
    else next.macros.push(macro);
    return next;
  }
  return invoke<Snapshot>("save_macro", { macroPreset: macro });
}

export async function deleteMacro(macroId: string): Promise<Snapshot> {
  if (!inTauri()) {
    const next = fallback();
    next.macros = next.macros.filter((item) => item.id !== macroId);
    return next;
  }
  return invoke<Snapshot>("delete_macro", { macroId });
}

export async function setActiveProfile(profileId: string): Promise<Snapshot> {
  if (!inTauri()) {
    const next = fallback();
    next.activeProfileId = profileId;
    return next;
  }
  return invoke<Snapshot>("set_active_profile", { profileId });
}

export async function setDefaultProfile(profileId: string): Promise<Snapshot> {
  return inTauri() ? invoke<Snapshot>("set_default_profile", { profileId }) : fallback();
}

export async function saveRules(rules: ApplicationRule[]): Promise<Snapshot> {
  if (!inTauri()) {
    const next = fallback();
    next.rules = rules;
    return next;
  }
  return invoke<Snapshot>("save_rules", { rules });
}

export async function saveSettings(settings: AppSettings): Promise<Snapshot> {
  if (!inTauri()) {
    const next = fallback();
    next.settings = settings;
    return next;
  }
  return invoke<Snapshot>("save_settings", { settings });
}

export async function refreshDevices(): Promise<Snapshot> {
  return inTauri() ? invoke<Snapshot>("refresh_devices") : fallback();
}

export async function openWindowsMouseSettings(): Promise<void> {
  if (inTauri()) await invoke<void>("open_windows_mouse_settings");
}

export async function applyProfile(profile: Profile, force = false): Promise<string> {
  if (!inTauri()) return "This feature is only available in the Windows app.";
  return invoke<string>("apply_profile", { profile, force });
}

export async function openLogsFolder(): Promise<void> {
  if (inTauri()) await invoke<void>("open_logs_folder");
}

export async function testMacro(actions: MacroAction[]): Promise<string> {
  if (!inTauri()) return "Macro testing is only available in the Windows app.";
  return invoke<string>("test_macro", { actions });
}

export async function listRunningApps(): Promise<RunningApplication[]> {
  return inTauri() ? invoke<RunningApplication[]>("list_running_apps") : [];
}

export async function exportConfig(path: string): Promise<string> {
  return invoke<string>("export_config", { path });
}

export async function importConfig(path: string): Promise<Snapshot> {
  return invoke<Snapshot>("import_config", { path });
}

export async function getAresonDpiValues(): Promise<number[]> {
  if (!inTauri()) return [100, 200, 300, 400, 500, 600, 700, 800, 900, 1000, 1100, 1200, 1300, 1400, 1500, 1600, 1700, 1800, 1900, 2000, 2100, 2200, 2300, 2400, 2500, 2600, 2700, 2800, 2900, 3000, 3200, 3600, 4000, 4800, 5000, 5500, 6000, 6400, 6600, 7000, 7200, 7300, 7400, 7500, 8000, 8500, 9000, 9600, 10000, 11000, 12000, 13000, 14000, 15000, 16000];
  return invoke<number[]>("get_areson_dpi_values");
}
