import { Check, Plus, Settings, Star } from "lucide-react";
import type { Profile, Snapshot } from "../types";
import { t } from "../i18n";

export function ProfileSidebar({ snapshot, currentId, onSelect, onAdd, onSettings }: {
  snapshot: Snapshot;
  currentId: string;
  onSelect: (id: string) => void;
  onAdd: () => void;
  onSettings: () => void;
}) {
  const profiles = [...snapshot.profiles].sort((a, b) => {
    if (a.id === snapshot.defaultProfileId) return -1;
    if (b.id === snapshot.defaultProfileId) return 1;
    return 0;
  });

  return (
    <aside className="sidebar">
      <div className="sidebar-heading"><span>{t("sidebar.profiles")}</span><button className="icon-button" onClick={onAdd} title={t("sidebar.addProfile")}><Plus size={17} /></button></div>
      <div className="profile-list">
        {profiles.map((profile) => (
          <ProfileItem key={profile.id} profile={profile} active={profile.id === currentId} applied={profile.id === snapshot.appliedProfileId}
            automatic={snapshot.rules.some((rule) => rule.profileId === profile.id && rule.enabled)} fallback={profile.id === snapshot.defaultProfileId}
            onClick={() => onSelect(profile.id)} />
        ))}
      </div>
      <div className="sidebar-footer"><button className="sidebar-settings" onClick={onSettings}><Settings size={17} /><span>{t("sidebar.settings")}</span></button></div>
    </aside>
  );
}

function ProfileItem({ profile, active, applied, automatic, fallback, onClick }: {
  profile: Profile; active: boolean; applied: boolean; automatic: boolean; fallback: boolean; onClick: () => void;
}) {
  return (
    <button className={`profile-item ${active ? "active" : ""} ${fallback ? "default-profile" : ""}`} onClick={onClick}>
      <span className="profile-color" style={{ background: profile.accent }} />
      <span className="profile-copy">
        <span className="profile-name-line"><strong>{profile.name}</strong>{fallback && <span className="default-badge"><Star size={10} fill="currentColor" />{t("app.defaultBadge")}</span>}</span>
        <small>{automatic ? t("sidebar.automatic") : fallback ? t("sidebar.default") : t("sidebar.manual")}</small>
      </span>
      {applied && <span className="applied-check" title={t("sidebar.applied")}><Check size={13} /></span>}
    </button>
  );
}
