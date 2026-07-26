import type { CSSProperties } from "react";
import { Moon, Rainbow, Sparkles, Sun } from "lucide-react";
import type { LightingMode, Profile } from "../types";
import { t } from "../i18n";

const modes: { id: LightingMode; label: string; icon: typeof Sun }[] = [
  { id: "steady", label: t("lighting.steady"), icon: Sun },
  { id: "breathing", label: t("lighting.breathing"), icon: Sparkles },
  { id: "rainbow", label: t("lighting.rainbow"), icon: Rainbow },
  { id: "off", label: t("lighting.off"), icon: Moon }
];

export function LightingEditor({ profile, onChange }: { profile: Profile; onChange: (profile: Profile) => void }) {
  const lighting = profile.hardware.lighting;
  const patch = (values: Partial<typeof lighting>) => {
    const next = structuredClone(profile);
    next.hardware.lighting = { ...next.hardware.lighting, ...values };
    onChange(next);
  };
  const duration = Math.max(0.8, 4.8 - lighting.speed * 0.038);
  const previewStyle = {
    "--light-color": lighting.mode === "off" ? "#11131a" : lighting.color,
    "--light-brightness": Math.max(0.08, lighting.brightness / 100),
    "--breath-duration": `${duration}s`
  } as CSSProperties;

  return (
    <section className="editor-page narrow-page">
      <div className="page-heading"><div><h1>{t("lighting.title")}</h1></div></div>
      <div className="lighting-modes">
        {modes.map(({ id, label, icon: Icon }) => <button key={id} className={lighting.mode === id ? "active" : ""} onClick={() => patch({ mode: id })}><Icon size={19} /><span>{label}</span></button>)}
      </div>
      <div className="lighting-card">
        <div className={`lighting-preview preview-${lighting.mode}`} style={previewStyle}><div className={`mouse-glow ${lighting.mode}`} /></div>
        <div className="lighting-controls">
          {lighting.mode !== "off" && lighting.mode !== "rainbow" && <label className="control-row"><span>{t("lighting.color")}</span><div className="color-control"><input type="color" value={lighting.color} onChange={(event) => patch({ color: event.target.value })} /><input value={lighting.color.toUpperCase()} onChange={(event) => /^#[0-9A-Fa-f]{6}$/.test(event.target.value) && patch({ color: event.target.value })} /></div></label>}
          {lighting.mode !== "off" && <label className="control-row"><span>{t("lighting.brightness")} <b>{lighting.brightness}%</b></span><input type="range" min={0} max={100} value={lighting.brightness} onChange={(event) => patch({ brightness: Number(event.target.value) })} /></label>}
          {lighting.mode === "breathing" && <label className="control-row"><span>{t("lighting.speed")} <b>{lighting.speed}%</b></span><input type="range" min={1} max={100} value={lighting.speed} onChange={(event) => patch({ speed: Number(event.target.value) })} /></label>}
        </div>
      </div>
    </section>
  );
}
