/** Chữ giao diện. Câu tiếng Việt là khóa; tiếng Anh ở `en.ts`, các ngôn ngữ khác ở `locales/<mã>.json`. */
import { readStored, writeStored } from "../lib/store";
import { en, patterns } from "./en";
import { BASE, FORMAT_LIKE, type Lang, LANGS as ALL, matchLang, RTL } from "./langs";

export type { Lang } from "./langs";

const KEY = "sfe.lang";
/** Câu có số đếm thì ghi mỗi dạng số nhiều một câu, theo tên của `Intl.PluralRules`. */
export type Phrase = string | Partial<Record<Intl.LDMLPluralRule, string>>;
export type Table = Record<string, Phrase>;
type Value = string | number;

const files = import.meta.glob<Table>("./locales/*.json", { import: "default" });
const ready = (code: Lang) => code === "vi" || code === "en" || `./locales/${code}.json` in files;
/** Các ngôn ngữ chọn được: đã có bản dịch. Thêm file vào `locales/` là có thêm ngôn ngữ. */
export const LANGS = ALL.filter(([code]) => ready(code));

/** Ngôn ngữ Windows đang dùng; chưa có bản dịch thì ngôn ngữ kế tiếp của người dùng, cuối cùng là tiếng Anh. */
export const systemLang = matchLang(navigator.languages, ready);
/** Lựa chọn trong Cài đặt; chưa chọn thì theo Windows. */
export const chosenLang: Lang | "system" = LANGS.find(([code]) => code === readStored(KEY))?.[0] ?? "system";
export const lang: Lang = chosenLang === "system" ? systemLang : chosenLang;
export const rtl = RTL.has(lang);
/** Cách viết ngày và số, cho `Intl`. Thiếu dữ liệu thì dùng ngôn ngữ viết giống, ngôn ngữ gốc hoặc tiếng Anh. */
export const locales: string[] = [FORMAT_LIKE[lang] ?? lang, BASE[lang] ?? "en", "en"];

/** Bảng dịch của một ngôn ngữ, đã gộp với ngôn ngữ gốc. Tiếng Việt và tiếng Anh không có file. */
export async function loadTable(code: Lang): Promise<Table> {
  const base = BASE[code];
  return { ...(base && (await loadTable(base))), ...(await files[`./locales/${code}.json`]?.()) };
}
// Nhiều bảng chữ được dựng ngay khi nạp mã, nên phải có bản dịch trước khi các module khác chạy.
const table = await loadTable(lang).catch((): Table => ({}));

document.documentElement.lang = lang;
document.documentElement.dir = rtl ? "rtl" : "ltr";

/** Đổi ngôn ngữ rồi nạp lại trang: nhiều bảng chữ được dựng ngay khi nạp mã. */
export function setLang(next: Lang | "system") {
  writeStored(KEY, next);
  location.reload();
}

/** Số trong một chỗ điền: `3`, `"1.234"`, `"12 345"`. Chữ thì không phải số đếm. */
const count = (value: Value) =>
  typeof value === "number" ? value : /^\d[\d.,\s'’]*$/.test(value) ? Number(value.replace(/\D/g, "")) : undefined;

/** Điền `{0}`, `{1}`; dạng số nhiều chọn theo số đầu tiên trong `values`. */
export function fill(phrase: Phrase, values: Value[], plural: Intl.PluralRules, isolate = false): string {
  const n = typeof phrase === "string" ? undefined : values.map(count).find((v) => v !== undefined);
  const text = typeof phrase === "string" ? phrase : ((n !== undefined && phrase[plural.select(n)]) || phrase.other!);
  return text.replace(/\{(\d+)\}/g, (all, i) => {
    const value = values[+i];
    if (value === undefined) return all;
    // Tên file chữ Latin nằm giữa câu Ả Rập: cách ly để dấu ngoặc và số không nhảy chỗ.
    return isolate && typeof value === "string" ? `\u2068${value}\u2069` : String(value);
  });
}
const plural = new Intl.PluralRules([lang, BASE[lang] ?? "en", "en"]);
const english = new Intl.PluralRules("en");

/** "1 items" thành "1 item". */
const singular = (text: string) => text.replace(/(?<![\d.,])1 (item|file|folder)s\b/g, "1 $1");
const own = <T>(from: Record<string, T>, key: string): T | undefined => (Object.hasOwn(from, key) ? from[key] : undefined);

/** `{0}`, `{1}` trong câu được thay bằng `values`. Thiếu bản dịch thì dùng tiếng Anh. */
export function translate(to: Lang, text: string, ...values: Value[]): string {
  if (to === "vi") return fill(text, values, plural);
  const found = to === lang ? own(table, text) : undefined;
  return found ? fill(found, values, plural, rtl) : singular(fill(own(en, text) ?? text, values, english));
}

export const t = (text: string, ...values: Value[]) => translate(lang, text, ...values);

/** Khóa dịch của một mẫu câu: `^Đã xóa (\d+) mục$` thành `Đã xóa {0} mục`. */
export function templateOf(pattern: RegExp): string {
  let hole = 0;
  return pattern.source.slice(1, -1).replace(/\((?:\\d|\.)\+\)/g, () => `{${hole++}}`).replace(/\\(.)/g, "$1");
}

/** Câu do phần Rust viết (lỗi, câu báo): có phần thay đổi thì khớp theo mẫu; nhiều câu nối bằng "·". */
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

/** Tên cho mục mới trên đĩa: như `t()` nhưng không có ký tự điều khiển chiều chữ. */
export const fileName = (text: string, ...values: Value[]) => t(text, ...values).replace(/[\u2066-\u2069]/g, "");

/** Đánh dấu một câu trong bảng dựng sẵn; nơi hiện ra gọi `t()` trên giá trị đó. */
export const msg = (text: string) => text;
