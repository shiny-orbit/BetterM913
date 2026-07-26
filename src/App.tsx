import { useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties } from "react";
import { listen } from "@tauri-apps/api/event";
import { BatteryCharging, BatteryMedium, Cable, Check, Cpu, Lightbulb, MousePointer2, RefreshCw, SlidersHorizontal, Star, UploadCloud, Usb, Wifi } from "lucide-react";
import type { BatteryStatus, Profile, Snapshot } from "./types";
import {
  applyProfile,
  deleteProfile,
  getAresonDpiValues,
  getSnapshot,
  refreshDevices,
  saveProfile,
  saveSettings,
  setActiveProfile
} from "./lib/api";
import { createDefaultProfile } from "./lib/defaults";
import { ProfileSidebar } from "./components/ProfileSidebar";
import { ButtonEditor } from "./components/ButtonEditor";
import { PerformanceEditor } from "./components/PerformanceEditor";
import { LightingEditor } from "./components/LightingEditor";
import { ProfileDialog } from "./components/ProfileDialog";
import { SettingsDialog } from "./components/SettingsDialog";
import { setLocale, t } from "./i18n";

const sectionIds = ["buttons", "performance", "lighting"] as const;
type SectionId = typeof sectionIds[number];
const clone = <T,>(value: T): T => structuredClone(value);
const findProfile = (snapshot: Snapshot, id: string) => snapshot.profiles.find((profile) => profile.id === id) ?? snapshot.profiles[0];
const executableName = (path?: string | null) => path?.split(/[\\/]/).pop() || null;

export default function App() {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [draft, setDraft] = useState<Profile | null>(null);
  const [section, setSection] = useState<SectionId>("buttons");
  const [selectedButton, setSelectedButton] = useState(0);
  const [profileDialog, setProfileDialog] = useState(false);
  const [settingsDialog, setSettingsDialog] = useState(false);
  const [status, setStatus] = useState(t("app.ready"));
  const [saveState, setSaveState] = useState<"saved" | "saving" | "error">("saved");
  const [busy, setBusy] = useState(false);
  const [dpiValues, setDpiValues] = useState<number[]>([]);
  const draftRef = useRef<Profile | null>(null);
  const snapshotRef = useRef<Snapshot | null>(null);
  const saveGeneration = useRef(0);

  useEffect(() => {
    Promise.all([getSnapshot(), getAresonDpiValues()]).then(([next, values]) => {
      setLocale(next.settings.language);
      setSnapshot(next);
      setDraft(clone(findProfile(next, next.activeProfileId)));
      setDpiValues(values);
    }).catch((error) => setStatus(String(error)));
  }, []);

  useEffect(() => { draftRef.current = draft; }, [draft]);
  useEffect(() => { snapshotRef.current = snapshot; }, [snapshot]);

  useEffect(() => {
    if (!snapshot || !draft) return;
    if (!draft.name.trim()) { setSaveState("saving"); return; }
    const saved = snapshot.profiles.find((profile) => profile.id === draft.id);
    if (saved && JSON.stringify(saved) === JSON.stringify(draft)) { setSaveState("saved"); return; }

    const generation = ++saveGeneration.current;
    setSaveState("saving");
    const timer = window.setTimeout(async () => {
      try {
        const submitted = JSON.stringify(draft);
        const next = await saveProfile(clone(draft));
        if (generation === saveGeneration.current) {
          setSnapshot(next);
          const normalized = next.profiles.find((profile) => profile.id === draft.id);
          setDraft((current) => current && JSON.stringify(current) === submitted && normalized ? clone(normalized) : current);
          setSaveState("saved");
        }
      } catch (error) {
        if (generation === saveGeneration.current) setSaveState("error");
        setStatus(t("status.saveFailed", { error: String(error) }));
      }
    }, 160);
    return () => window.clearTimeout(timer);
  }, [draft, snapshot]);

  useEffect(() => {
    if (!("__TAURI_INTERNALS__" in window)) return;
    const pending = [
      listen<string>("active-profile-changed", async () => {
        const currentDraft = draftRef.current;
        const currentSnapshot = snapshotRef.current;
        if (currentDraft && currentSnapshot) {
          const saved = currentSnapshot.profiles.find((profile) => profile.id === currentDraft.id);
          if (saved && JSON.stringify(saved) !== JSON.stringify(currentDraft)) {
            saveGeneration.current += 1;
            try { await saveProfile(clone(currentDraft)); }
            catch (error) { setStatus(t("status.saveFailed", { error: String(error) })); }
          }
        }
        const next = await getSnapshot();
        setSnapshot(next);
        setDraft(clone(findProfile(next, next.activeProfileId)));
        setSelectedButton(0);
      }),
      listen<string | null>("foreground-app-changed", (event) => setSnapshot((current) => current ? { ...current, foregroundExecutable: event.payload } : current)),
      listen<BatteryStatus>("battery-changed", (event) => setSnapshot((current) => current ? { ...current, battery: event.payload } : current)),
      listen<Snapshot>("device-connection-changed", (event) => setSnapshot((current) => current ? {
        ...current,
        devices: event.payload.devices,
        battery: event.payload.battery,
        reconnectRequired: event.payload.reconnectRequired,
        appliedProfileId: event.payload.appliedProfileId
      } : current)),
      listen<number>("macro-runtime-ready", () => setSnapshot((current) => current ? { ...current, macroRuntimeReady: true } : current)),
      listen<string>("hardware-auto-applied", async (event) => { setStatus(event.payload); setSnapshot(await getSnapshot()); }),
      listen<string>("hardware-auto-error", (event) => setStatus(t("status.autoApplyFailed", { error: event.payload }))),
      listen<string>("macro-error", (event) => { setSnapshot((current) => current ? { ...current, macroRuntimeReady: false } : current); setStatus(t("status.macroFailed", { error: event.payload })); }),
      listen<string>("macro-hotkey-event", (event) => setStatus(event.payload)),
      listen("configuration-imported", async () => { const next = await getSnapshot(); setLocale(next.settings.language); setSnapshot(next); setDraft(clone(findProfile(next, next.activeProfileId))); })
    ];
    return () => { pending.forEach((item) => void item.then((unlisten) => unlisten())); };
  }, []);

  const savedProfile = useMemo(() => snapshot && draft ? snapshot.profiles.find((profile) => profile.id === draft.id) : null, [snapshot, draft]);
  const dirty = Boolean(savedProfile && draft && JSON.stringify(savedProfile) !== JSON.stringify(draft));
  if (!snapshot || !draft) return <main className="loading"><span className="loading-spinner" /><span>{t("app.loading")}</span></main>;

  const sections = [
    { id: "buttons" as const, label: t("app.buttons"), icon: MousePointer2 },
    { id: "performance" as const, label: t("app.dpi"), icon: Cpu },
    { id: "lighting" as const, label: t("app.lighting"), icon: Lightbulb }
  ];
  const writableDevices = snapshot.devices.filter((device) => device.writeSafe);
  const connectedDevice = snapshot.settings.preferredDevice === "wireless"
    ? snapshot.devices.find((device) => device.transport === "wireless")
    : snapshot.settings.preferredDevice === "wired"
      ? snapshot.devices.find((device) => device.transport === "wired")
      : snapshot.devices.find((device) => device.transport === "wired") ?? snapshot.devices.find((device) => device.transport === "wireless");
  const writeDevice = snapshot.settings.preferredDevice === "wireless"
    ? writableDevices.find((device) => device.transport === "wireless")
    : snapshot.settings.preferredDevice === "wired"
      ? writableDevices.find((device) => device.transport === "wired")
      : writableDevices.find((device) => device.transport === "wired") ?? writableDevices[0];
  const deviceConnected = Boolean(connectedDevice);
  const selectedTransportAvailable = snapshot.settings.preferredDevice === "auto" || Boolean(writeDevice);
  const needsReconnect = snapshot.reconnectRequired || !selectedTransportAvailable;
  const connectionLabel = !connectedDevice ? t("app.disconnected") : connectedDevice.transport === "wired" ? t("app.usb") : t("app.wireless");
  const isDefault = snapshot.defaultProfileId === draft.id;
  const assignedApps = snapshot.rules.filter((rule) => rule.profileId === draft.id && rule.enabled).map((rule) => rule.executable);
  const activeApp = executableName(snapshot.foregroundExecutable);

  const flushDraft = async () => {
    if (!dirty) return snapshot;
    const next = await saveProfile(clone(draft));
    setSnapshot(next);
    setSaveState("saved");
    return next;
  };
  const selectProfile = async (profileId: string) => {
    if (profileId === draft.id) return;
    try { await flushDraft(); const next = await setActiveProfile(profileId); setSnapshot(next); setDraft(clone(findProfile(next, profileId))); setSelectedButton(0); }
    catch (error) { setStatus(t("status.profileSwitchFailed", { error: String(error) })); }
  };
  const addProfile = async () => {
    const nextProfile = createDefaultProfile(crypto.randomUUID(), "New profile");
    nextProfile.accent = draft.accent;
    try { await saveProfile(nextProfile); const next = await setActiveProfile(nextProfile.id); setSnapshot(next); setDraft(clone(nextProfile)); setProfileDialog(true); }
    catch (error) { setStatus(String(error)); }
  };
  const duplicateProfile = async () => {
    const copy = clone(draft); copy.id = crypto.randomUUID(); copy.name = `${draft.name} copy`;
    try { await saveProfile(copy); const next = await setActiveProfile(copy.id); setSnapshot(next); setDraft(copy); setStatus(t("status.profileDuplicated")); }
    catch (error) { setStatus(String(error)); }
  };
  const removeProfile = async () => {
    if (snapshot.profiles.length <= 1) return setStatus(t("status.lastProfile"));
    if (!window.confirm(t("status.confirmDelete", { name: draft.name }))) return;
    try { const next = await deleteProfile(draft.id); setSnapshot(next); setDraft(clone(findProfile(next, next.activeProfileId))); setProfileDialog(false); }
    catch (error) { setStatus(String(error)); }
  };
  const applyCurrentProfile = async () => {
    setBusy(true);
    try {
      saveGeneration.current += 1;
      let currentSnapshot = await saveProfile(clone(draft));
      setSnapshot(currentSnapshot); setSaveState("saved");
      if (!currentSnapshot.settings.hardwareAccessEnabled) {
        if (!window.confirm(t("status.enableMouseAccess"))) return;
        currentSnapshot = await saveSettings({ ...currentSnapshot.settings, hardwareAccessEnabled: true });
        setSnapshot(currentSnapshot);
      }
      setStatus(await applyProfile(clone(draft)));
      setSnapshot(await getSnapshot());
    } catch (error) { setStatus(t("status.applyFailed", { error: String(error) })); }
    finally { setBusy(false); }
  };

  return <div className="app-shell" style={{ "--accent": draft.accent } as CSSProperties}>
    <ProfileSidebar snapshot={snapshot} currentId={draft.id} onSelect={(id) => void selectProfile(id)} onAdd={() => void addProfile()} onSettings={() => setSettingsDialog(true)} />
    <main className="main-area">
      <header className="topbar">
        <div className="profile-title"><button className={`profile-title-button ${isDefault ? "is-default" : ""}`} onClick={() => setProfileDialog(true)}><span className="profile-title-dot" /><div><span className="profile-heading-line"><strong>{draft.name}</strong>{isDefault && <span className="top-default-badge"><Star size={10} fill="currentColor" />{t("app.defaultBadge")}</span>}</span><small>{assignedApps.join(", ") || t("app.manualProfile")}</small></div><SlidersHorizontal size={16} /></button></div>
        <nav className="section-tabs">{sections.map(({ id, label, icon: Icon }) => <button key={id} className={section === id ? "active" : ""} onClick={() => setSection(id)}><Icon size={16} />{label}</button>)}</nav>
        <div className="top-actions"><BatteryPill battery={snapshot.battery} /><button className={`device-pill ${deviceConnected ? "connected" : ""} ${needsReconnect ? "reconnect" : ""}`} title={needsReconnect ? t("app.reconnectHint") : writeDevice?.selectionReason ?? connectedDevice?.selectionReason} onClick={async () => { try { const next = await refreshDevices(); setSnapshot(next); setStatus(next.devices.some((device) => next.settings.preferredDevice === "auto" ? device.transport === "wired" || device.transport === "wireless" : device.transport === next.settings.preferredDevice) ? t("status.deviceFound") : t("status.deviceMissing")); } catch (error) { setStatus(String(error)); } }}>{needsReconnect ? <RefreshCw size={14} /> : connectedDevice?.transport === "wired" ? <Usb size={14} /> : connectedDevice ? <Wifi size={14} /> : <Cable size={14} />}{needsReconnect ? t("app.reconnect") : connectionLabel}</button><button className="apply-button" disabled={busy || !writeDevice} onClick={() => void applyCurrentProfile()}><UploadCloud size={17} />{busy ? t("app.applying") : t("app.apply")}</button></div>
      </header>
      <div className="content-area">
        {needsReconnect && <div className="connection-alert"><div><strong>{t("app.reconnect")}</strong><span>{t("app.reconnectHint")}</span></div><button onClick={async () => { try { setSnapshot(await refreshDevices()); setStatus(t("status.deviceFound")); } catch (error) { setStatus(String(error)); } }}><RefreshCw size={14} />{t("app.reconnect")}</button></div>}
        {section === "buttons" && <ButtonEditor profile={draft} profiles={snapshot.profiles} macros={snapshot.macros} selectedIndex={selectedButton} macroRuntimeReady={snapshot.macroRuntimeReady} onSelect={setSelectedButton} onChange={setDraft} onMacrosChange={(macros) => setSnapshot((current) => current ? { ...current, macros } : current)} setStatus={setStatus} />}
        {section === "performance" && <PerformanceEditor profile={draft} dpiValues={dpiValues} onChange={setDraft} />}
        {section === "lighting" && <LightingEditor profile={draft} onChange={setDraft} />}
      </div>
      <footer className="statusbar"><span className={`save-indicator ${saveState}`}><Check size={13} />{saveState === "saving" ? t("app.saving") : saveState === "error" ? t("app.notSaved") : t("app.saved")}</span><span className="status-message">{status}</span><span className="active-app-label">{activeApp ? t("app.activeApp", { app: activeApp }) : t("app.noActiveApp")}</span></footer>
    </main>
    {profileDialog && <ProfileDialog snapshot={snapshot} profile={draft} onProfileChange={setDraft} onSnapshot={setSnapshot} onDuplicate={() => void duplicateProfile()} onDelete={() => void removeProfile()} onClose={() => setProfileDialog(false)} setStatus={setStatus} />}
    {settingsDialog && <SettingsDialog snapshot={snapshot} onSnapshot={(next, reloadProfile = false) => { setLocale(next.settings.language); setSnapshot(next); const active = findProfile(next, next.activeProfileId); if (reloadProfile || active.id !== draft.id) { saveGeneration.current += 1; setDraft(clone(active)); } }} onClose={() => setSettingsDialog(false)} setStatus={setStatus} />}
  </div>;
}

function BatteryPill({ battery }: { battery: BatteryStatus }) {
  const percent = battery.percentage ?? null;
  const stateText = battery.state === "wired" ? t("battery.wired") : battery.charging === true ? t("battery.charging") : battery.charging === false ? t("battery.notCharging") : battery.state === "reported" || battery.state === "estimated" ? t("battery.chargingUnknown") : battery.state === "unavailable" ? t("battery.unavailable") : t("battery.disconnected");
  const title = battery.state === "reported" ? `${t("battery.tooltipReported")} ${stateText}.` : battery.estimated ? t("battery.tooltipEstimated") : battery.state === "wired" ? t("battery.tooltipWired") : t("battery.label");
  const Icon = battery.state === "wired" || battery.charging === true ? BatteryCharging : BatteryMedium;
  return <div className={`battery-pill battery-${battery.state}`} title={title}><Icon size={17} /><div className="battery-copy"><strong>{percent === null ? t("battery.disconnected") : `${percent}%`}</strong><span>{stateText}</span></div><div className="battery-meter"><i style={{ width: `${percent === null ? 0 : Math.max(4, Math.min(100, percent))}%` }} /></div></div>;
}
