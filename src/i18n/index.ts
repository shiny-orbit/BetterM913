import en from "./en.json";

export type Locale = "en";
type Catalog = typeof en;
const catalogs: Record<Locale, Catalog> = { en };
let locale: Locale = "en";

export function setLocale(value: string) {
  locale = value in catalogs ? value as Locale : "en";
}

export function t(path: string, params: Record<string, string | number> = {}): string {
  const value = path.split(".").reduce<unknown>((current, key) => {
    if (current && typeof current === "object" && key in current) return (current as Record<string, unknown>)[key];
    return undefined;
  }, catalogs[locale]);
  const text = typeof value === "string" ? value : path;
  return text.replace(/\{(\w+)\}/g, (_, key: string) => String(params[key] ?? `{${key}}`));
}

export const availableLocales = [{ id: "en" as const, label: "English" }];
