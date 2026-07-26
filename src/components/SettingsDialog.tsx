import { X } from "lucide-react";
import { open, save } from "@tauri-apps/plugin-dialog";
import type { AppSettings, Snapshot } from "../types";
import { exportConfig, importConfig, openLogsFolder, openWindowsMouseSettings, saveSettings } from "../lib/api";
import { availableLocales, setLocale, t } from "../i18n";

export function SettingsDialog({ snapshot, onSnapshot, onClose, setStatus }: {
  snapshot: Snapshot;
  onSnapshot: (snapshot: Snapshot, reloadProfile?: boolean) => void;
  onClose: () => void;
  setStatus: (message: string) => void;
}) {
  const patch = async (values: Partial<AppSettings>) => {
    try {
      const next = await saveSettings({ ...snapshot.settings, ...values });
      if (values.language) setLocale(values.language);
      onSnapshot(next);
    } catch (error) { setStatus(t("settings.settingFailed", { error: String(error) })); }
  };
  const exportBackup = async () => {
    try { const path = await save({ defaultPath: "BetterM913-backup.json", filters: [{ name: "JSON", extensions: ["json"] }] }); if (path) setStatus(await exportConfig(path)); }
    catch (error) { setStatus(t("settings.exportFailed", { error: String(error) })); }
  };
  const importBackup = async () => {
    try { const path = await open({ multiple: false, filters: [{ name: "JSON", extensions: ["json"] }] }); if (typeof path === "string") { onSnapshot(await importConfig(path), true); setStatus(t("settings.imported")); } }
    catch (error) { setStatus(t("settings.importFailed", { error: String(error) })); }
  };

  return <div className="modal-backdrop" onMouseDown={(event) => event.target === event.currentTarget && onClose()}><div className="modal settings-modal">
    <div className="modal-header"><div><h2>{t("settings.title")}</h2></div><button className="icon-button" onClick={onClose}><X size={18} /></button></div>
    <div className="settings-group">
      <Setting title={t("settings.autoProfiles")} description={t("settings.autoProfilesDescription")} enabled={snapshot.settings.autoSwitchProfiles} onToggle={() => void patch({ autoSwitchProfiles: !snapshot.settings.autoSwitchProfiles })} />
      <Setting title={t("settings.tray")} description={t("settings.trayDescription")} enabled={snapshot.settings.minimizeToTray} onToggle={() => void patch({ minimizeToTray: !snapshot.settings.minimizeToTray })} />
      <Setting title={t("settings.startup")} description={t("settings.startupDescription")} enabled={snapshot.settings.launchAtStartup} onToggle={() => void patch({ launchAtStartup: !snapshot.settings.launchAtStartup })} />
      <Setting title={t("settings.startMinimized")} description={t("settings.startMinimizedDescription")} enabled={snapshot.settings.startMinimized} onToggle={() => void patch({ startMinimized: !snapshot.settings.startMinimized })} />
    </div>
    <div className="modal-section language-row"><div><strong>{t("settings.language")}</strong></div><select value={snapshot.settings.language} onChange={(event) => void patch({ language: event.target.value })}>{availableLocales.map((locale) => <option key={locale.id} value={locale.id}>{locale.label}</option>)}</select></div>
    <div className="modal-section language-row"><div><strong>{t("settings.connection")}</strong><span>{t("settings.connectionDescription")}</span></div><select value={snapshot.settings.preferredDevice} onChange={(event) => void patch({ preferredDevice: event.target.value as AppSettings["preferredDevice"] })}><option value="auto">{t("settings.connectionAuto")}</option><option value="wireless">{t("settings.connectionWireless")}</option><option value="wired">{t("settings.connectionWired")}</option></select></div>
    <div className="modal-section backup-row"><div><strong>{t("settings.backup")}</strong><span>{t("settings.backupDescription")}</span></div><div><button onClick={() => void exportBackup()}>{t("settings.export")}</button><button onClick={() => void importBackup()}>{t("settings.import")}</button></div></div>
    <div className="modal-section backup-row"><div><strong>{t("settings.logs")}</strong><span>{t("settings.logsDescription")}</span></div><div><button onClick={() => void openLogsFolder().catch((error) => setStatus(String(error)))}>{t("settings.openLogs")}</button></div></div>
    <div className="modal-section backup-row"><div><strong>{t("settings.windowsMouse")}</strong><span>{t("settings.windowsMouseDescription")}</span></div><div><button onClick={() => void openWindowsMouseSettings().catch((error) => setStatus(String(error)))}>{t("settings.openWindowsMouse")}</button></div></div>
  </div></div>;
}

function Setting({ title, description, enabled, onToggle }: { title: string; description: string; enabled: boolean; onToggle: () => void }) {
  return <button className="setting-item" onClick={onToggle}><div><strong>{title}</strong><span>{description}</span></div><span className={`switch ${enabled ? "on" : ""}`}><span /></span></button>;
}
