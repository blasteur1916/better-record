import type { Dictionary, Text } from "./fr";

/** The languages of the interface, by their own names. */
export const languages = {
  en: "English",
  fr: "Français",
  es: "Español",
  de: "Deutsch",
  pt: "Português",
  it: "Italiano",
} as const;

export type Language = keyof typeof languages;

const CHOICE = "language";

const dictionaries: Record<Exclude<Language, "en">, () => Promise<{ default: Dictionary }>> = {
  fr: () => import("./fr"),
  es: () => import("./es"),
  de: () => import("./de"),
  pt: () => import("./pt"),
  it: () => import("./it"),
};

const isLanguage = (value: string): value is Language => Object.hasOwn(languages, value);

/** The first of the computer's languages the app speaks, or else English. */
export function pickLanguage(preferred: readonly string[]): Language {
  for (const tag of preferred) {
    const base = tag.toLowerCase().split(/[-_]/)[0] ?? "";
    if (isLanguage(base)) return base;
  }
  return "en";
}

/** The language chosen in the settings; `null` follows the computer. */
export function chosenLanguage(): Language | null {
  const saved = localStorage.getItem(CHOICE);
  return saved !== null && isLanguage(saved) ? saved : null;
}

/** Texts are read once, when the page loads: it is loaded again. */
export function chooseLanguage(choice: Language | null): void {
  if (choice === null) localStorage.removeItem(CHOICE);
  else localStorage.setItem(CHOICE, choice);
  window.location.reload();
}

let current: Language = "en";
let dictionary: Partial<Record<string, string>> = {};

/** To be awaited before any module with texts is loaded. */
export async function loadLanguage(): Promise<void> {
  const next = chosenLanguage() ?? pickLanguage(navigator.languages);
  if (next !== "en") dictionary = (await dictionaries[next]()).default;
  current = next;
  document.documentElement.lang = next;
}

export const currentLanguage = (): Language => current;

/** `text` in the language of the interface, its `{names}` replaced. */
export function t(text: Text, values: Readonly<Record<string, string | number>> = {}): string {
  return (dictionary[text] ?? text).replace(/\{(\w+)\}/g, (whole, name: string) => String(values[name] ?? whole));
}

/**
 * A text that comes from elsewhere (the engine, a name): as it is if it is not
 * known. Errors say what was being done before the reason ("not supported: the
 * webcam is not plugged in"), or a detail after it: the known part is enough.
 */
export function translated(text: string): string {
  const whole = dictionary[text];
  if (whole !== undefined) return whole;
  const cuts = [...text.matchAll(/: /g)].map((m) => m.index);
  for (const cut of cuts) {
    const reason = dictionary[text.slice(cut + 2)];
    if (reason !== undefined) return reason;
  }
  for (const cut of cuts.reverse()) {
    const start = dictionary[text.slice(0, cut)];
    if (start !== undefined) return `${start} (${text.slice(cut + 2)})`;
  }
  return text;
}
