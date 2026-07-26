import { useEffect, useMemo, useRef, useState } from "react";
import { ChevronDown, Keyboard, Play, Save, Trash2 } from "lucide-react";
import type { ButtonAssignment, MacroAction, MacroPreset, MacroTrigger, Profile } from "../types";
import {
  buttonAssignmentLabel,
  keyboardAction,
  keyboardModifierForEvent,
  mediaAssignmentOptions,
  mouseAssignmentOptions,
  normalizeKeyToken,
  normalizeKeyboardCombination,
  parseButtonAssignment,
  quickFunctionKeys
} from "../lib/buttonAssignments";
import { deleteMacro, saveMacro, testMacro } from "../lib/api";
import { t } from "../i18n";

const macroDefaults: Record<MacroAction["type"], MacroAction> = {
  "key-combo": { type: "key-combo", keys: ["CTRL", "C"] },
  text: { type: "text", text: "" },
  delay: { type: "delay", milliseconds: 100 },
  launch: { type: "launch", executable: "", arguments: [] },
  profile: { type: "profile", profileId: "" },
  "mouse-click": { type: "mouse-click", button: "left", clicks: 1 },
  "mouse-wheel": { type: "mouse-wheel", delta: 120, horizontal: false },
  script: { type: "script", source: "# BetterScript\nkey CTRL+SHIFT+S\ndelay 100ms\ntext \"Hello\"" },
  disabled: { type: "disabled" }
};

export function ButtonEditor({ profile, profiles, macros, selectedIndex, macroRuntimeReady, onSelect, onChange, onMacrosChange, setStatus }: {
  profile: Profile;
  profiles: Profile[];
  macros: MacroPreset[];
  selectedIndex: number;
  macroRuntimeReady: boolean;
  onSelect: (index: number) => void;
  onChange: (profile: Profile) => void;
  setStatus: (message: string) => void;
  onMacrosChange: (macros: MacroPreset[]) => void;
}) {
  const assignment = profile.buttonLayout[selectedIndex];
  const binding = profile.buttons[selectedIndex];
  const parsed = useMemo(() => parseButtonAssignment(assignment.action), [assignment.action]);
  const directHotkey = singleFunctionKey(assignment.action);
  const macroEnabled = Boolean(directHotkey && binding.hotkey === directHotkey);

  const updateAssignment = (action: string) => {
    const next = structuredClone(profile);
    const previousHotkey = singleFunctionKey(next.buttonLayout[selectedIndex].action);
    const nextHotkey = singleFunctionKey(action);
    next.buttonLayout[selectedIndex].action = action;
    if (!nextHotkey || (next.buttons[selectedIndex].hotkey && previousHotkey !== nextHotkey)) {
      next.buttons[selectedIndex].hotkey = "";
    }
    onChange(next);
  };

  const updateBinding = (patch: Partial<typeof binding>) => {
    const next = structuredClone(profile);
    next.buttons[selectedIndex] = { ...next.buttons[selectedIndex], ...patch };
    onChange(next);
  };

  const toggleMacro = () => {
    if (!directHotkey) return;
    if (!macroEnabled && profile.buttons.some((item, index) => index !== selectedIndex && item.hotkey === directHotkey)) {
      setStatus(t("buttons.duplicateMacroKey", { key: directHotkey }));
      return;
    }
    updateBinding({ hotkey: macroEnabled ? "" : directHotkey });
  };

  const setLayout = (kind: "mmo" | "function" | "disabled") => {
    const next = structuredClone(profile);
    const actions = kind === "mmo"
      ? ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "MINUS", "EQUAL"].map((value) => `kbd:${value}`)
      : kind === "function"
        ? quickFunctionKeys.map((value) => `kbd:${value}`)
        : Array.from({ length: 12 }, () => "disabled");
    next.buttonLayout = actions.map((action, index) => ({ button: `side${index + 1}`, action }));
    next.buttons.forEach((item) => { item.hotkey = ""; });
    onChange(next);
  };

  return (
    <section className="editor-page buttons-page">
      <div className="page-heading">
        <div><h1>{t("buttons.title")}</h1><p>{t("buttons.description")}</p></div>
        <div className="preset-menu">
          <details><summary>{t("buttons.layout")} <ChevronDown size={15} /></summary><div>
            <button onClick={() => setLayout("mmo")}>{t("buttons.presetMmo")}</button>
            <button onClick={() => setLayout("function")}>{t("buttons.presetFunction")}</button>
            <button onClick={() => setLayout("disabled")}>{t("buttons.presetDisabled")}</button>
          </div></details>
        </div>
      </div>

      <div className="button-workspace">
        <div className="mouse-button-card">
          <div className="button-grid">
            {profile.buttonLayout.map((item, index) => (
              <button key={item.button} className={selectedIndex === index ? "selected" : ""} onClick={() => onSelect(index)}>
                <span>{index + 1}</span><strong>{buttonAssignmentLabel(item.action)}</strong>
              </button>
            ))}
          </div>
        </div>

        <div className="button-detail-card">
          <div className="detail-heading"><div className="button-badge">{selectedIndex + 1}</div><div><h2>{t("buttons.button", { number: selectedIndex + 1 })}</h2><span>{buttonAssignmentLabel(assignment.action)}</span></div></div>
          <AssignmentEditor key={selectedIndex} assignment={assignment} parsedKind={parsed.kind} onChange={updateAssignment} />

          <div className="divider" />
          <div className="macro-header">
            <div><h3>{t("buttons.macro")}</h3><p>{t("buttons.macroDescription")}</p></div>
            <button className={`switch ${macroEnabled ? "on" : ""}`} disabled={!directHotkey} onClick={toggleMacro} aria-label={t("buttons.macro")}><span /></button>
          </div>

          {!directHotkey && <div className="inline-note">{t("buttons.macroNeedsFKey")}</div>}
          {directHotkey && macroEnabled && !macroRuntimeReady && <div className="inline-note warning">{t("app.macroUnavailable")}</div>}
          {directHotkey && macroEnabled && <MacroEditor binding={binding} profiles={profiles} macros={macros} onChange={updateBinding} onMacrosChange={onMacrosChange} setStatus={setStatus} />}
          {directHotkey && !macroEnabled && <div className="inline-note success">{t("buttons.directPassThrough", { key: directHotkey })}</div>}
        </div>
      </div>
    </section>
  );
}

function AssignmentEditor({ assignment, parsedKind, onChange }: {
  assignment: ButtonAssignment;
  parsedKind: ReturnType<typeof parseButtonAssignment>["kind"];
  onChange: (action: string) => void;
}) {
  const parsed = parseButtonAssignment(assignment.action);
  const [recording, setRecording] = useState(false);
  const [keyboardText, setKeyboardText] = useState(parsed.value.replaceAll("+", " + "));
  const committedKeyboardValue = useRef(parsed.value);
  const pressedModifiers = useRef(new Set<string>());
  const recordedKey = useRef(false);

  useEffect(() => {
    if (!recording && parsed.value !== committedKeyboardValue.current) {
      setKeyboardText(parsed.value.replaceAll("+", " + "));
      committedKeyboardValue.current = parsed.value;
    }
  }, [parsed.value, recording]);

  useEffect(() => {
    pressedModifiers.current.clear();
    recordedKey.current = false;
    if (!recording) return;

    const commitRecorded = (tokens: string[]) => {
      const combination = normalizeKeyboardCombination(tokens.join("+"));
      if (!combination) return;
      const normalized = keyboardAction(combination);
      committedKeyboardValue.current = combination;
      setKeyboardText(combination.replaceAll("+", " + "));
      onChange(normalized);
      setRecording(false);
      pressedModifiers.current.clear();
    };

    const handleKeyDown = (event: globalThis.KeyboardEvent) => {
      event.preventDefault();
      event.stopPropagation();
      const modifier = keyboardModifierForEvent(event);
      if (modifier) {
        pressedModifiers.current.add(modifier);
        return;
      }
      const key = normalizeKeyToken(event.key);
      if (!key || ["CTRL", "SHIFT", "ALT", "WIN", "LCTRL", "LSHIFT", "RCTRL", "RSHIFT", "LALT", "RALT", "LWIN", "RWIN"].includes(key)) return;
      recordedKey.current = true;
      commitRecorded([...pressedModifiers.current, key]);
    };

    const handleKeyUp = (event: globalThis.KeyboardEvent) => {
      const modifier = keyboardModifierForEvent(event);
      if (!modifier) return;
      event.preventDefault();
      event.stopPropagation();
      if (!recordedKey.current && pressedModifiers.current.size > 0) {
        commitRecorded([...pressedModifiers.current]);
      }
      pressedModifiers.current.delete(modifier);
    };

    window.addEventListener("keydown", handleKeyDown, true);
    window.addEventListener("keyup", handleKeyUp, true);
    return () => {
      window.removeEventListener("keydown", handleKeyDown, true);
      window.removeEventListener("keyup", handleKeyUp, true);
      pressedModifiers.current.clear();
    };
  }, [onChange, recording]);

  const commitKeyboard = () => {
    const raw = keyboardText.trim();
    // Keep a trailing separator as an editable intermediate state. Filtering
    // empty tokens here would turn "CTRL +" back into "CTRL" on blur.
    if (!raw || raw.endsWith("+")) return;
    const normalized = keyboardAction(raw);
    if (normalized === "kbd:") return;
    const committed = normalized.slice(4);
    committedKeyboardValue.current = committed;
    setKeyboardText(committed.replaceAll("+", " + "));
    onChange(normalized);
  };

  const setKind = (nextKind: string) => {
    if (nextKind === "keyboard") onChange("kbd:F13");
    else if (nextKind === "mouse") onChange("mouse-back");
    else if (nextKind === "media") onChange("media-play-pause");
    else onChange("disabled");
  };

  return (
    <div className="assignment-editor">
      <label><span>{t("buttons.function")}</span><select value={parsedKind} onChange={(event) => setKind(event.target.value)}>
        <option value="keyboard">{t("buttons.keyboard")}</option><option value="mouse">{t("buttons.mouse")}</option><option value="media">{t("buttons.media")}</option><option value="disabled">{t("buttons.disabled")}</option>
      </select></label>
      {parsedKind === "keyboard" && <>
        <label><span>{t("buttons.shortcut")}</span><div className="record-row"><input value={keyboardText} onChange={(event) => setKeyboardText(event.target.value)} onBlur={commitKeyboard} onKeyDown={(event) => { if (event.key === "Enter") { event.preventDefault(); commitKeyboard(); } }} placeholder={t("buttons.shortcutPlaceholder")} /><button type="button" className={recording ? "recording" : ""} onClick={() => setRecording(!recording)}><Keyboard size={16} />{recording ? t("buttons.recordNow") : t("buttons.record")}</button></div></label>
        <div className="quick-keys">{quickFunctionKeys.map((key) => <button key={key} className={parsed.value === key ? "active" : ""} onClick={() => onChange(`kbd:${key}`)}>{key}</button>)}</div>
      </>}
      {parsedKind === "mouse" && <label><span>{t("buttons.mouse")}</span><select value={parsed.value} onChange={(event) => onChange(event.target.value)}>{mouseAssignmentOptions.map((option) => <option key={option.value} value={option.value}>{option.label}</option>)}</select></label>}
      {parsedKind === "media" && <label><span>{t("buttons.media")}</span><select value={parsed.value} onChange={(event) => onChange(event.target.value)}>{mediaAssignmentOptions.map((option) => <option key={option.value} value={option.value}>{option.label}</option>)}</select></label>}
    </div>
  );
}

function MacroEditor({ binding, profiles, macros, onChange, onMacrosChange, setStatus }: {
  binding: Profile["buttons"][number];
  profiles: Profile[];
  macros: MacroPreset[];
  onChange: (patch: Partial<Profile["buttons"][number]>) => void;
  onMacrosChange: (macros: MacroPreset[]) => void;
  setStatus: (message: string) => void;
}) {
  const [selectedMacroId, setSelectedMacroId] = useState("");
  const actions = binding.actions.length ? binding.actions : [{ type: "disabled" } as MacroAction];
  const setActions = (nextActions: MacroAction[]) => onChange({ actions: nextActions.length ? nextActions : [{ type: "disabled" }] });
  const add = (type: MacroAction["type"]) => {
    const action = structuredClone(macroDefaults[type]);
    if (action.type === "profile") action.profileId = profiles[0]?.id ?? "";
    setActions(actions.length === 1 && actions[0].type === "disabled" ? [action] : [...actions, action]);
  };
  const loadPreset = (id: string) => {
    setSelectedMacroId(id);
    const preset = macros.find((item) => item.id === id);
    if (preset) setActions(structuredClone(preset.actions));
  };
  const savePreset = async () => {
    const existing = macros.find((item) => item.id === selectedMacroId);
    const name = window.prompt(t("buttons.saveMacroPrompt"), existing?.name ?? t("buttons.newMacro"));
    if (!name?.trim()) return;
    try {
      const preset: MacroPreset = { id: existing?.id ?? crypto.randomUUID(), name: name.trim(), actions: structuredClone(actions) };
      const next = await saveMacro(preset);
      onMacrosChange(next.macros);
      setSelectedMacroId(preset.id);
      setStatus(t("buttons.macroSaved"));
    } catch (error) { setStatus(String(error)); }
  };
  const removePreset = async () => {
    if (!selectedMacroId) return;
    const preset = macros.find((item) => item.id === selectedMacroId);
    if (!preset || !window.confirm(`${t("buttons.deleteMacroPrompt")} ${preset.name}?`)) return;
    try {
      const next = await deleteMacro(selectedMacroId);
      onMacrosChange(next.macros);
      setSelectedMacroId("");
      setStatus(t("buttons.macroDeleted"));
    } catch (error) { setStatus(String(error)); }
  };

  return <div className="macro-editor">
    <div className="macro-options">
      <label><span>{t("buttons.trigger")}</span><select value={binding.trigger} onChange={(event) => onChange({ trigger: event.target.value as MacroTrigger })}><option value="press">{t("buttons.triggerPress")}</option><option value="while-held">{t("buttons.triggerHold")}</option><option value="toggle">{t("buttons.triggerToggle")}</option></select></label>
      <label className="check-line"><input type="checkbox" checked={!binding.consumeHotkey} onChange={() => onChange({ consumeHotkey: !binding.consumeHotkey })} /><span>{t("buttons.passThrough")}</span></label>
      {binding.trigger !== "press" && <label><span>{t("buttons.interval")}</span><input type="number" min={25} max={60000} value={binding.repeatIntervalMs} onChange={(event) => onChange({ repeatIntervalMs: Math.max(25, Number(event.target.value)) })} /></label>}
    </div>
    <div className="macro-library"><div><strong>{t("buttons.savedMacros")}</strong><span>{t("buttons.savedMacrosDescription")}</span></div><div className="macro-library-actions"><select value={selectedMacroId} onChange={(event) => loadPreset(event.target.value)}><option value="">{t("buttons.chooseMacro")}</option>{macros.map((macro) => <option key={macro.id} value={macro.id}>{macro.name}</option>)}</select><button onClick={() => void savePreset()}><Save size={14} />{t("buttons.saveMacro")}</button>{selectedMacroId && <button className="macro-delete-button" onClick={() => void removePreset()} title={t("buttons.deleteMacro")}><Trash2 size={14} /></button>}</div></div>
    <div className="macro-toolbar"><strong>{t("buttons.sequence")}</strong><div><select defaultValue="" onChange={(event) => { if (event.target.value) add(event.target.value as MacroAction["type"]); event.currentTarget.value = ""; }}><option value="" disabled>{t("buttons.addAction")}</option><option value="key-combo">{t("buttons.keyCombo")}</option><option value="text">{t("buttons.text")}</option><option value="delay">{t("buttons.delay")}</option><option value="launch">{t("buttons.launch")}</option><option value="profile">{t("buttons.profile")}</option><option value="mouse-click">{t("buttons.mouseClick")}</option><option value="mouse-wheel">{t("buttons.mouseWheel")}</option><option value="script">{t("buttons.script")}</option></select><button onClick={async () => { try { setStatus(await testMacro(actions)); } catch (error) { setStatus(String(error)); } }}><Play size={14} />{t("buttons.test")}</button></div></div>
    <div className="macro-steps">{actions.map((action, index) => <div className="macro-step" key={`${index}-${action.type}`}><span className="step-number">{index + 1}</span><ActionFields action={action} profiles={profiles} onChange={(nextAction) => { const next = structuredClone(actions); next[index] = nextAction; setActions(next); }} /><button className="remove-step" onClick={() => setActions(actions.filter((_, itemIndex) => itemIndex !== index))}><Trash2 size={15} /></button></div>)}</div>
  </div>;
}

function ActionFields({ action, profiles, onChange }: { action: MacroAction; profiles: Profile[]; onChange: (action: MacroAction) => void }) {
  if (action.type === "key-combo") return <KeyComboFields action={action} onChange={onChange} />;
  if (action.type === "text") return <div className="step-fields"><select value={action.type} disabled><option>{t("buttons.text")}</option></select><input value={action.text} onChange={(event) => onChange({ ...action, text: event.target.value })} /></div>;
  if (action.type === "delay") return <div className="step-fields"><select value={action.type} disabled><option>{t("buttons.delay")}</option></select><input type="number" value={action.milliseconds} onChange={(event) => onChange({ ...action, milliseconds: Math.max(0, Number(event.target.value)) })} /></div>;
  if (action.type === "launch") return <LaunchActionFields action={action} onChange={onChange} />;
  if (action.type === "profile") return <div className="step-fields"><select value={action.type} disabled><option>{t("buttons.profile")}</option></select><select value={action.profileId} onChange={(event) => onChange({ ...action, profileId: event.target.value })}>{profiles.map((profile) => <option key={profile.id} value={profile.id}>{profile.name}</option>)}</select></div>;
  if (action.type === "mouse-click") return <div className="step-fields wide"><select value={action.type} disabled><option>{t("buttons.mouseClick")}</option></select><select value={action.button} onChange={(event) => onChange({ ...action, button: event.target.value as typeof action.button })}><option value="left">{t("buttons.left")}</option><option value="right">{t("buttons.right")}</option><option value="middle">{t("buttons.middle")}</option><option value="x1">{t("buttons.back")}</option><option value="x2">{t("buttons.forward")}</option></select><input type="number" min={1} max={10} value={action.clicks} onChange={(event) => onChange({ ...action, clicks: Number(event.target.value) })} /></div>;
  if (action.type === "mouse-wheel") return <div className="step-fields wide"><select value={action.type} disabled><option>{t("buttons.mouseWheel")}</option></select><select value={action.horizontal ? "horizontal" : "vertical"} onChange={(event) => onChange({ ...action, horizontal: event.target.value === "horizontal" })}><option value="vertical">{t("buttons.vertical")}</option><option value="horizontal">{t("buttons.horizontal")}</option></select><input type="number" step={120} value={action.delta} onChange={(event) => onChange({ ...action, delta: Number(event.target.value) })} /></div>;
  if (action.type === "script") return <div className="script-fields"><div className="step-fields"><select value={action.type} disabled><option>{t("buttons.script")}</option></select><span className="script-language-badge">BetterScript</span></div><textarea rows={9} spellCheck={false} value={action.source} onChange={(event) => onChange({ ...action, source: event.target.value })} /><p>{t("buttons.scriptHelp")}</p></div>;
  return <div className="step-fields"><select value="disabled" disabled><option>{t("buttons.disabled")}</option></select></div>;
}

function KeyComboFields({ action, onChange }: {
  action: Extract<MacroAction, { type: "key-combo" }>;
  onChange: (action: MacroAction) => void;
}) {
  const committed = action.keys.join("+");
  const [text, setText] = useState(action.keys.join(" + "));
  const committedRef = useRef(committed);

  useEffect(() => {
    if (committed !== committedRef.current) {
      setText(action.keys.join(" + "));
      committedRef.current = committed;
    }
  }, [action.keys, committed]);

  const commit = () => {
    const raw = text.trim();
    // A trailing + is a valid editing state, not an empty key to discard.
    if (!raw || raw.endsWith("+")) return;
    const normalized = normalizeKeyboardCombination(raw);
    const keys = normalized.split("+").filter(Boolean);
    if (!keys.length) return;
    const nextValue = keys.join("+");
    committedRef.current = nextValue;
    setText(keys.join(" + "));
    onChange({ ...action, keys });
  };

  return <div className="step-fields"><select value={action.type} disabled><option>{t("buttons.keyCombo")}</option></select><input value={text} onChange={(event) => setText(event.target.value)} onBlur={commit} onKeyDown={(event) => { if (event.key === "Enter") { event.preventDefault(); commit(); } }} placeholder={t("buttons.shortcutPlaceholder")} /></div>;
}

function singleFunctionKey(action: string): string | null {
  const parsed = parseButtonAssignment(action);
  return parsed.kind === "keyboard" && /^F(?:1[3-9]|2[0-4])$/.test(parsed.value) ? parsed.value : null;
}


function formatArguments(arguments_: string[]): string {
  return arguments_.map((argument) => {
    if (!/[\s"\\]/.test(argument)) return argument;
    return `"${argument.replace(/(["\\])/g, "\\$1")}"`;
  }).join(" ");
}

function parseArguments(input: string): string[] {
  const result: string[] = [];
  let current = "";
  let quoted = false;
  for (let index = 0; index < input.length; index += 1) {
    const character = input[index];
    if (character === "\\" && (input[index + 1] === '"' || input[index + 1] === "\\")) {
      current += input[index + 1];
      index += 1;
      continue;
    }
    if (character === '"') { quoted = !quoted; continue; }
    if (/\s/.test(character) && !quoted) {
      if (current) { result.push(current); current = ""; }
      continue;
    }
    current += character;
  }
  if (current) result.push(current);
  return result;
}

function LaunchActionFields({ action, onChange }: {
  action: Extract<MacroAction, { type: "launch" }>;
  onChange: (action: MacroAction) => void;
}) {
  const serialized = formatArguments(action.arguments);
  const [argumentText, setArgumentText] = useState(serialized);
  useEffect(() => { setArgumentText(serialized); }, [serialized]);
  const commitArguments = () => onChange({ ...action, arguments: parseArguments(argumentText) });

  return <div className="step-fields wide">
    <select value={action.type} disabled><option>{t("buttons.launch")}</option></select>
    <input value={action.executable} placeholder={t("buttons.programPath")} onChange={(event) => onChange({ ...action, executable: event.target.value })} />
    <input value={argumentText} placeholder={t("buttons.arguments")} onChange={(event) => setArgumentText(event.target.value)} onBlur={commitArguments} onKeyDown={(event) => { if (event.key === "Enter") { event.preventDefault(); commitArguments(); } }} />
  </div>;
}
