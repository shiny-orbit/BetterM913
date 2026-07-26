import type { Profile } from "../types";
import { t } from "../i18n";

export function PerformanceEditor({ profile, dpiValues, onChange }: { profile: Profile; dpiValues: number[]; onChange: (profile: Profile) => void }) {
  const updateStage = (index: number, patch: Partial<Profile["hardware"]["dpiStages"][number]>) => {
    const next = structuredClone(profile);
    next.hardware.dpiStages[index] = { ...next.hardware.dpiStages[index], ...patch };
    if (patch.enabled === false) for (let cursor = index; cursor < next.hardware.dpiStages.length; cursor += 1) next.hardware.dpiStages[cursor].enabled = false;
    if (patch.enabled === true) for (let cursor = 0; cursor <= index; cursor += 1) next.hardware.dpiStages[cursor].enabled = true;
    onChange(next);
  };
  return (
    <section className="editor-page narrow-page">
      <div className="page-heading"><div><h1>{t("dpi.title")}</h1></div></div>
      <div className="settings-card"><div className="setting-line"><div><strong>{t("dpi.pollingRate")}</strong><span>{t("dpi.pollingDescription")}</span></div><select value={profile.hardware.pollingRate} onChange={(event) => { const next = structuredClone(profile); next.hardware.pollingRate = Number(event.target.value) as Profile["hardware"]["pollingRate"]; onChange(next); }}>{[125,250,500,1000].map((value) => <option key={value} value={value}>{value} Hz</option>)}</select></div></div>
      <div className="dpi-list">{profile.hardware.dpiStages.map((stage, index) => <div className={`dpi-row ${stage.enabled ? "enabled" : ""}`} key={index}>
        <button className={`switch ${stage.enabled ? "on" : ""}`} onClick={() => index === 0 ? undefined : updateStage(index, { enabled: !stage.enabled })} aria-label={t(stage.enabled ? "dpi.disableStage" : "dpi.enableStage", { number: index + 1 })}><span /></button>
        <div className="dpi-index">{index + 1}</div><div className="dpi-copy"><strong>{t("dpi.stage", { number: index + 1 })}</strong><span>{stage.enabled ? t("dpi.active") : t("dpi.skipped")}</span></div>
        <select disabled={!stage.enabled} value={stage.value} onChange={(event) => updateStage(index, { value: Number(event.target.value) })}>{dpiValues.map((value) => <option key={value} value={value}>{value} DPI</option>)}</select>
      </div>)}</div>
    </section>
  );
}
