import { useMemo, useState } from "react";
import { Copy, Plus, RefreshCw, Star, Trash2, X } from "lucide-react";
import type { ApplicationRule, Profile, RunningApplication, Snapshot } from "../types";
import { listRunningApps, saveRules, setDefaultProfile } from "../lib/api";
import { t } from "../i18n";

export function ProfileDialog({ snapshot, profile, onProfileChange, onSnapshot, onDuplicate, onDelete, onClose, setStatus }: {
  snapshot: Snapshot;
  profile: Profile;
  onProfileChange: (profile: Profile) => void;
  onSnapshot: (snapshot: Snapshot) => void;
  onDuplicate: () => void;
  onDelete: () => void;
  onClose: () => void;
  setStatus: (message: string) => void;
}) {
  const [apps, setApps] = useState<RunningApplication[]>([]);
  const [newExecutable, setNewExecutable] = useState("");
  const [showApps, setShowApps] = useState(false);
  const isDefault = snapshot.defaultProfileId === profile.id;
  const rules = useMemo(() => snapshot.rules.filter((rule) => rule.profileId === profile.id), [snapshot.rules, profile.id]);
  const visibleApps = useMemo(() => {
    const query = newExecutable.trim().toLowerCase();
    return apps.filter((app) => !query || app.executable.toLowerCase().includes(query) || app.path.toLowerCase().includes(query)).slice(0, 50);
  }, [apps, newExecutable]);

  const persistRules = async (nextRules: ApplicationRule[]) => {
    try { onSnapshot(await saveRules(nextRules)); }
    catch (error) { setStatus(t("profile.ruleFailed", { error: String(error) })); }
  };

  const addExecutable = async (executable: string) => {
    const input = executable.trim();
    const value = input.split(/[\\/]/).pop()?.trim() ?? "";
    if (!value || rules.some((rule) => rule.executable.toLowerCase() === value.toLowerCase())) return;
    const withoutPreviousOwner = snapshot.rules.filter((rule) => rule.executable.toLowerCase() !== value.toLowerCase());
    await persistRules([...withoutPreviousOwner, { id: crypto.randomUUID(), executable: value, profileId: profile.id, matchKind: "file-name", enabled: true }]);
    setNewExecutable("");
    setShowApps(false);
  };

  return <div className="modal-backdrop" onMouseDown={(event) => event.target === event.currentTarget && onClose()}>
    <div className="modal profile-modal">
      <div className="modal-header"><div><h2>{t("profile.edit")}</h2>{isDefault && <span className="default-profile-callout"><Star size={13} fill="currentColor" />{t("profile.default")}</span>}</div><button className="icon-button" onClick={onClose}><X size={18} /></button></div>
      <div className="modal-section two-fields">
        <label><span>{t("profile.name")}</span><input value={profile.name} onChange={(event) => onProfileChange({ ...profile, name: event.target.value })} onBlur={() => { if (!profile.name.trim()) onProfileChange({ ...profile, name: t("profile.unnamed") }); }} /></label>
        <label><span>{t("profile.color")}</span><div className="color-control"><input type="color" value={profile.accent} onChange={(event) => onProfileChange({ ...profile, accent: event.target.value })} /><input value={profile.accent.toUpperCase()} readOnly /></div></label>
      </div>
      <div className="modal-section">
        <div className="section-row"><div><strong>{t("profile.assignedApps")}</strong><span>{t("profile.assignedAppsDescription")}</span></div><button className="small-button" onClick={async () => { try { setApps(await listRunningApps()); setShowApps(true); } catch (error) { setStatus(String(error)); } }}><RefreshCw size={14} />{t("profile.runningApps")}</button></div>
        <div className="app-tags">{rules.length === 0 && <span className="empty-copy">{t("profile.noApps")}</span>}{rules.map((rule) => <span className="app-tag" key={rule.id}>{rule.executable}<button onClick={() => void persistRules(snapshot.rules.filter((item) => item.id !== rule.id))}><X size={12} /></button></span>)}</div>
        <div className="add-app-row"><input value={newExecutable} onChange={(event) => setNewExecutable(event.target.value)} placeholder={t("profile.appPlaceholder")} onKeyDown={(event) => event.key === "Enter" && void addExecutable(newExecutable)} /><button onClick={() => void addExecutable(newExecutable)}><Plus size={15} />{t("profile.add")}</button></div>
        {showApps && <div className="app-picker">{visibleApps.map((app) => <button key={app.path} onClick={() => void addExecutable(app.executable)}><strong>{app.executable}</strong><span>{app.path}</span></button>)}</div>}
      </div>
      <div className="modal-section profile-actions">
        <button className={isDefault ? "active default-action" : ""} disabled={isDefault} onClick={async () => { try { onSnapshot(await setDefaultProfile(profile.id)); } catch (error) { setStatus(String(error)); } }}><Star size={16} fill={isDefault ? "currentColor" : "none"} />{isDefault ? t("profile.default") : t("profile.makeDefault")}</button>
        <button onClick={onDuplicate}><Copy size={16} />{t("profile.duplicate")}</button>
        <button className="danger" onClick={onDelete}><Trash2 size={16} />{t("profile.delete")}</button>
      </div>
    </div>
  </div>;
}
