import { t } from "../i18n";

export type AssignmentKind = "keyboard" | "mouse" | "media" | "disabled";
export interface ParsedButtonAssignment { kind: AssignmentKind; value: string; }
export interface AssignmentOption { value: string; label: string; }

export const mouseAssignmentOptions: AssignmentOption[] = [
  { value: "mouse-left", label: t("assignments.mouseLeft") },
  { value: "mouse-right", label: t("assignments.mouseRight") },
  { value: "mouse-middle", label: t("assignments.mouseMiddle") },
  { value: "mouse-back", label: t("assignments.mouseBack") },
  { value: "mouse-forward", label: t("assignments.mouseForward") },
  { value: "dpi-up", label: t("assignments.dpiUp") },
  { value: "dpi-down", label: t("assignments.dpiDown") },
  { value: "dpi-cycle", label: t("assignments.dpiCycle") },
  { value: "rgb-toggle", label: t("assignments.rgbToggle") }
];

export const mediaAssignmentOptions: AssignmentOption[] = [
  { value: "media-play-pause", label: t("assignments.playPause") },
  { value: "media-next", label: t("assignments.nextTrack") },
  { value: "media-previous", label: t("assignments.previousTrack") },
  { value: "media-stop", label: t("assignments.stop") },
  { value: "media-volume-up", label: t("assignments.volumeUp") },
  { value: "media-volume-down", label: t("assignments.volumeDown") },
  { value: "media-mute", label: t("assignments.mute") },
  { value: "media-calculator", label: t("assignments.calculator") },
  { value: "media-browser-back", label: t("assignments.browserBack") },
  { value: "media-browser-forward", label: t("assignments.browserForward") },
  { value: "media-browser-refresh", label: t("assignments.browserRefresh") }
];

const directLabels = new Map([...mouseAssignmentOptions, ...mediaAssignmentOptions].map((option) => [option.value, option.label]));
const aliases: Record<string, string> = {
  CONTROL: "CTRL", CTL: "CTRL", WINDOWS: "WIN", META: "WIN", SUPER: "WIN", RETURN: "ENTER",
  ESC: "ESCAPE", DEL: "DELETE", INS: "INSERT", PGUP: "PAGEUP", PGDN: "PAGEDOWN", SPACEBAR: "SPACE",
  " ": "SPACE", "-": "MINUS", "=": "EQUAL", ",": "COMMA", ".": "PERIOD", "/": "SLASH",
  "\\": "BACKSLASH", ";": "SEMICOLON", "'": "QUOTE", "[": "LBRACKET", "]": "RBRACKET",
  "`": "GRAVE", "+": "EQUAL", "_": "MINUS", ":": "SEMICOLON", "\"": "QUOTE",
  "<": "COMMA", ">": "PERIOD", "?": "SLASH", "{": "LBRACKET", "}": "RBRACKET",
  "|": "BACKSLASH", "~": "GRAVE", ARROWUP: "UP", ARROWDOWN: "DOWN", ARROWLEFT: "LEFT", ARROWRIGHT: "RIGHT"
};
const modifierOrder = [
  "CTRL", "LCTRL", "RCTRL",
  "SHIFT", "LSHIFT", "RSHIFT",
  "ALT", "LALT", "RALT",
  "WIN", "LWIN", "RWIN"
];

export interface KeyboardEventLike {
  key: string;
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
  metaKey: boolean;
  location?: number;
}

export function keyboardModifierForEvent(event: KeyboardEventLike): string | null {
  if (event.key === "Control") return event.location === 2 ? "RCTRL" : "LCTRL";
  if (event.key === "Shift") return event.location === 2 ? "RSHIFT" : "LSHIFT";
  if (event.key === "Alt") return event.location === 2 ? "RALT" : "LALT";
  if (event.key === "Meta") return event.location === 2 ? "RWIN" : "LWIN";
  return null;
}

export function normalizeKeyToken(token: string): string {
  if (token === " ") return "SPACE";
  const upper = token.trim().toUpperCase().replace(/\s+/g, "");
  return aliases[upper] ?? upper;
}
export function normalizeKeyboardCombination(value: string): string {
  const unique = [...new Set(value.split("+").map(normalizeKeyToken).filter(Boolean))];
  return [...modifierOrder.filter((modifier) => unique.includes(modifier)), ...unique.filter((token) => !modifierOrder.includes(token))].join("+");
}
export function keyboardAction(value: string): string { return `kbd:${normalizeKeyboardCombination(value)}`; }
export function parseButtonAssignment(action: string): ParsedButtonAssignment {
  const normalized = action.trim();
  const lower = normalized.toLowerCase();
  if (!normalized || lower === "disabled") return { kind: "disabled", value: "" };
  if (lower.startsWith("kbd:")) return { kind: "keyboard", value: normalizeKeyboardCombination(normalized.slice(4)) };
  if (/^f(?:[1-9]|1\d|2[0-4])$/i.test(normalized)) return { kind: "keyboard", value: normalized.toUpperCase() };
  if (/^key-/i.test(normalized)) return { kind: "keyboard", value: normalizeKeyToken(normalized.slice(4)) };
  if (lower.startsWith("media-")) return { kind: "media", value: lower };
  if (directLabels.has(lower)) return { kind: "mouse", value: lower };
  return { kind: "keyboard", value: normalizeKeyboardCombination(normalized) };
}
export function buttonAssignmentLabel(action: string): string {
  const parsed = parseButtonAssignment(action);
  if (parsed.kind === "disabled") return t("assignments.disabled");
  if (parsed.kind === "keyboard") return parsed.value.replaceAll("+", " + ") || t("assignments.none");
  return directLabels.get(parsed.value) ?? parsed.value;
}
export function eventToKeyboardCombination(event: KeyboardEventLike): string | null {
  if (["Control", "Shift", "Alt", "Meta"].includes(event.key)) return null;
  const tokens: string[] = [];
  if (event.ctrlKey) tokens.push("CTRL");
  if (event.shiftKey) tokens.push("SHIFT");
  if (event.altKey) tokens.push("ALT");
  if (event.metaKey) tokens.push("WIN");
  const key = normalizeKeyToken(event.key);
  if (key && !tokens.includes(key)) tokens.push(key);
  return normalizeKeyboardCombination(tokens.join("+"));
}
export const quickFunctionKeys = Array.from({ length: 12 }, (_, index) => `F${index + 13}`);
