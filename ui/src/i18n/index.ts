/**
 * UI strings. Vietnamese strings are keys; English lives in `en.ts` and other languages in
 * `locales/<code>.json`.
 */
import { readStored, writeStored } from "../lib/store";
import { en, patterns } from "./en";
import { BASE, FORMAT_LIKE, type Lang, LANGS as ALL, matchLang, RTL } from "./langs";

export type { Lang } from "./langs";

const KEY = "sfe.lang";
/** Strings with counts define one entry per plural category, named as in `Intl.PluralRules`. */
export type Phrase = string | Partial<Record<Intl.LDMLPluralRule, string>>;
export type Table = Record<string, Phrase>;
type Value = string | number;

const files = import.meta.glob<Table>("./locales/*.json", { import: "default" });
const ready = (code: Lang) => code === "vi" || code === "en" || `./locales/${code}.json` in files;
/** Selectable languages with translations. Adding a file to `locales/` adds a language. */
export const LANGS = ALL.filter(([code]) => ready(code));

/** Current Windows language; falls back to the user's next language, then English. */
export const systemLang = matchLang(navigator.languages, ready);
/** Selection in Settings; follows Windows when unset. */
export const chosenLang: Lang | "system" = LANGS.find(([code]) => code === readStored(KEY))?.[0] ?? "system";
export const lang: Lang = chosenLang === "system" ? systemLang : chosenLang;
export const rtl = RTL.has(lang);
/**
 * Date and number locale for `Intl`. If data is missing, falls back to a locale with
 * similar formatting, the base language, or English.
 */
export const locales: string[] = [FORMAT_LIKE[lang] ?? lang, BASE[lang] ?? "en", "en"];

/** Translation table for a language, merged with its base. Vietnamese and English have no file. */
export async function loadTable(code: Lang): Promise<Table> {
  const base = BASE[code];
  return { ...(base && (await loadTable(base))), ...(await files[`./locales/${code}.json`]?.()) };
}
// Many string tables are built at module load time, so load translations before other modules run.
const table = await loadTable(lang).catch((): Table => ({}));

document.documentElement.lang = lang;
document.documentElement.dir = rtl ? "rtl" : "ltr";

/** Switch language and reload the page: many string tables are built at module load time. */
export function setLang(next: Lang | "system") {
  writeStored(KEY, next);
  location.reload();
}

/** Numeric placeholder value: `3`, `"1.234"`, `"12 345"`. Text is not a count. */
const count = (value: Value) =>
  typeof value === "number" ? value : /^\d[\d.,\s'’]*$/.test(value) ? Number(value.replace(/\D/g, "")) : undefined;

/** Fill `{0}`, `{1}`; plural form is chosen from the first number in `values`. */
export function fill(phrase: Phrase, values: Value[], plural: Intl.PluralRules, isolate = false): string {
  const n = typeof phrase === "string" ? undefined : values.map(count).find((v) => v !== undefined);
  const text = typeof phrase === "string" ? phrase : ((n !== undefined && phrase[plural.select(n)]) || phrase.other!);
  return text.replace(/\{(\d+)\}/g, (all, i) => {
    const value = values[+i];
    if (value === undefined) return all;
    // Latin filenames inside Arabic sentences: isolate them so parentheses and digits stay in place.
    return isolate && typeof value === "string" ? `\u2068${value}\u2069` : String(value);
  });
}
const plural = new Intl.PluralRules([lang, BASE[lang] ?? "en", "en"]);
const english = new Intl.PluralRules("en");

/** "1 items" to "1 item". */
const singular = (text: string) => text.replace(/(?<![\d.,])1 (item|file|folder)s\b/g, "1 $1");
const own = <T>(from: Record<string, T>, key: string): T | undefined => (Object.hasOwn(from, key) ? from[key] : undefined);

/** Replace `{0}`, `{1}` with `values`. Falls back to English if untranslated. */
export function translate(to: Lang, text: string, ...values: Value[]): string {
  if (to === "vi") return fill(text, values, plural);
  const found = to === lang ? own(table, text) : undefined;
  return found ? fill(found, values, plural, rtl) : singular(fill(own(en, text) ?? text, values, english));
}

export const t = (text: string, ...values: Value[]) => translate(lang, text, ...values);

/** Translation key for a pattern: `^Đã xóa (\d+) mục$` becomes `Đã xóa {0} mục`. */
export function templateOf(pattern: RegExp): string {
  let hole = 0;
  return pattern.source.slice(1, -1).replace(/\((?:\\d|\.)\+\)/g, () => `{${hole++}}`).replace(/\\(.)/g, "$1");
}

/**
 * Messages from Rust (errors, notices): dynamic ones match by pattern; multiple are joined with
 * "·".
 */
export function translateMessage(to: Lang, message: string): string {
  if (to === "vi") return message;
  return message
    .split(" · ")
    .map((part) => {
      if (Object.hasOwn(en, part)) return translate(to, part);
      for (const [pattern, text] of patterns) {
        const found = pattern.exec(part);
        if (!found) continue;
        const phrase = to === lang ? own(table, templateOf(pattern)) : undefined;
        return phrase ? fill(phrase, found.slice(1), plural, rtl) : singular(fill(text, found.slice(1), english));
      }
      return part;
    })
    .join(" · ");
}

export const tm = (message: string) => translateMessage(lang, message);

/** Name for a new item on disk: like `t()`, but without bidi control characters. */
export const fileName = (text: string, ...values: Value[]) => t(text, ...values).replace(/[\u2066-\u2069]/g, "");

/** Mark a string in a static table; call sites pass the value to `t()` when rendering. */
export const msg = (text: string) => text;
