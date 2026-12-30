/// <reference types="vite/client" />
/** Every locale file: complete keys, placeholders, plural forms, and expected script. */
import { expect, it } from "vitest";
import { fill, LANGS as CHOICES, type Phrase, type Table, templateOf } from ".";
import { en, patterns } from "./en";
import { BASE, FORMAT_LIKE, type Lang, LANGS, matchLang } from "./langs";

const load = <T>(files: Record<string, T>) => new Map(Object.entries(files).map(([path, file]) => [path.replace(/^.*\/|\.\w+$/g, ""), file]));
const locales = load(import.meta.glob<Table>("./locales/*.json", { import: "default", eager: true }));
const words = load(import.meta.glob<Record<string, Record<string, string>>>("../../../extensions/_sdk/words/*.js", { import: "default", eager: true }));

const source: Record<string, string> = { ...en, ...Object.fromEntries(patterns.map(([pattern, text]) => [templateOf(pattern), text])) };
const texts = (phrase: Phrase) => (typeof phrase === "string" ? [phrase] : Object.values(phrase));
const holes = (text: string) => [...new Set(text.match(/\{\d+\}/g))].sort().join();
/** Regional variants only store overrides. */
const partial = (code: string) => code in BASE || code === "en-GB";
const codes = LANGS.map(([code]) => code).filter((code) => code !== "vi" && code !== "en");

/** Plural categories used for integers. */
function forms(code: string) {
  const rules = new Intl.PluralRules([code, "en"]);
  return new Set([...Array(201).keys(), 1000, 1e6].map((n) => rules.select(n)));
}

it("mỗi file dịch là một ngôn ngữ trong danh sách, và có chữ cho trình xem", () => {
  expect([...locales.keys()].filter((code) => !codes.includes(code as (typeof codes)[number]))).toEqual([]);
  expect([...words.keys()].sort()).toEqual([...[...locales.keys()].filter((code) => !partial(code)), "en", "vi"].sort());
  expect(CHOICES.map(([code]) => code).sort()).toEqual([...locales.keys(), "en", "vi"].sort());
});

it.each([...locales])("%s: đủ câu, đủ chỗ điền, đủ dạng số nhiều", (code, table) => {
  expect(Object.keys(table).filter((key) => !Object.hasOwn(source, key))).toEqual([]);
  if (!partial(code)) expect(Object.keys(source).filter((key) => !Object.hasOwn(table, key))).toEqual([]);
  const wanted = forms(code);
  const wrong = Object.entries(table).filter(([key, phrase]) => {
    if (texts(phrase).some((text) => !text.trim())) return true;
    if (typeof phrase === "string") return holes(phrase) !== holes(key);
    // "one" and "two" forms may spell out the number and omit the count; "other" must include it.
    return holes(phrase.other ?? "") !== holes(key) || [...wanted].some((form) => !phrase[form]) || texts(phrase).some((text) => holes(text).split(",").some((hole) => hole && !key.includes(hole)));
  });
  expect(wrong).toEqual([]);
});

/** Primary script of the language; proper nouns and shortcuts remain Latin. */
const SCRIPTS: Record<string, string[]> = { Jpan: ["Han", "Hiragana", "Katakana"], Kore: ["Hangul"], Hans: ["Han"], Hant: ["Han"] };
it.each([...locales].filter(([code]) => !partial(code)))("%s: viết đúng bộ chữ và không chép nguyên tiếng Anh", (code, table) => {
  const script = new Intl.Locale(code).maximize().script!;
  const long = Object.entries(table).filter(([key]) => (source[key].replace(/\{\d+\}/g, "").match(/[A-Za-z]{2,}/g) ?? []).length >= 4);
  const native = new RegExp(`[${(SCRIPTS[script] ?? [script]).map((name) => `\\p{Script=${name}}`).join("")}]`, "u");
  expect(long.filter(([, phrase]) => texts(phrase).some((text) => !native.test(text)))).toEqual([]);
  expect(long.filter(([key, phrase]) => phrase === source[key] || phrase === key)).toEqual([]);
});

it.each([...words])("trình xem, %s: đủ câu và chỗ điền", (_code, table) => {
  const shape = (of: Record<string, Record<string, string>>) =>
    Object.entries(of).flatMap(([id, list]) => Object.entries(list).map(([key, text]) => `${id} ${key} ${holes(text)}`)).sort();
  expect(shape(table)).toEqual(shape(words.get("en")!));
});

it("chọn ngôn ngữ theo Windows", () => {
  const cases: [string[], Lang][] = [
    [["vi-VN"], "vi"], [["en-US"], "en"], [["en-AU"], "en-GB"], [["de-AT"], "de"], [["fr-CA"], "fr-CA"], [["fr-BE"], "fr"],
    [["es-AR"], "es-MX"], [["es-419"], "es-MX"], [["es"], "es"], [["pt"], "pt-BR"], [["pt-AO"], "pt-PT"],
    [["zh-HK"], "zh-TW"], [["zh-SG"], "zh-CN"], [["zh-Hant-TW"], "zh-TW"], [["no"], "nb"], [["nn-NO"], "nn"], [["iw-IL"], "he"],
    [["sr-Latn-RS"], "sr-Latn"], [["sr-Cyrl-RS"], "sr-Cyrl"], [["sr-Cyrl-BA"], "sr-Cyrl-BA"], [["quz-PE"], "quz"], [["fil-PH"], "fil"],
    [["ca-ES-valencia"], "ca-valencia"], [["ca-ES"], "ca"], [["az-Latn-AZ"], "az"], [["uz-Latn-UZ"], "uz"], [["bs-Latn-BA"], "bs"], [["chr-Cher-US"], "chr"],
    // Different script falls through to the next language; falls back to English if nothing matches.
    [["pa-Arab-PK", "ur-PK"], "ur"], [["rm-CH", "de-CH"], "de"], [["rm-CH"], "en"], [["???", "ja"], "ja"], [[], "en"],
  ];
  for (const [wanted, code] of cases) expect([wanted, matchLang(wanted)]).toEqual([wanted, code]);
  // Untranslated: use another regional variant of the same language, then the next language.
  const ready = (code: Lang) => ["es", "de", "pt-BR"].includes(code);
  expect([["es-AR"], ["pt-PT"], ["tr-TR", "de-DE"], ["tr-TR"]].map((wanted) => matchLang(wanted, ready))).toEqual(["es", "pt-BR", "de", "en"]);
  // Every language code in the list must resolve to itself.
  for (const [code] of LANGS) expect(matchLang([code])).toBe(code);
});

it("dạng số nhiều chọn theo số đầu tiên", () => {
  const files = { one: "{0} файл", few: "{0} файла", many: "{0} файлов", other: "{0} файла" };
  const russian = new Intl.PluralRules("ru");
  expect([1, 3, 5, 21, "1 005"].map((n) => fill(files, [n], russian))).toEqual(["1 файл", "3 файла", "5 файлов", "21 файл", "1 005 файлов"]);
  expect(fill({ one: "{0}: {1} plik", other: "{0}: {1} pliki" }, ["Bộ cài", 1], new Intl.PluralRules("pl"))).toBe("Bộ cài: 1 plik");
  expect(fill("{0} (mới)", ["a (2).txt"], russian, true)).toBe("\u2068a (2).txt\u2069 (mới)");
});

it("khóa của mẫu câu Rust khớp với chính mẫu đó", () => {
  for (const [pattern] of patterns) expect(templateOf(pattern).replace(/\{\d\}/g, "7")).toMatch(pattern);
});

it.each(Object.entries(FORMAT_LIKE))("%s mượn cách viết ngày của %s: cùng thứ tự ngày, tháng, năm", (code, like) => {
  const order = (tag: string) =>
    new Intl.DateTimeFormat(tag, { day: "2-digit", month: "2-digit", year: "numeric" }).formatToParts(0).map((p) => p.type).filter((type) => type !== "literal");
  expect(order(like)).toEqual(order(code));
});
