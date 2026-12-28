/** Chữ giao diện. Câu tiếng Việt là khóa; tiếng Anh tra trong bảng `en`. */
import { readStored, writeStored } from "../lib/store";
import { en, patterns } from "./en";

const KEY = "sfe.lang";
export type Lang = "vi" | "en";

export const LANGS: readonly [Lang, string][] = [
  ["vi", "Tiếng Việt"],
  ["en", "English"],
];

export const lang: Lang = readStored(KEY) === "en" ? "en" : "vi";

/** Đổi ngôn ngữ rồi nạp lại trang: nhiều bảng chữ được dựng ngay khi nạp mã. */
export function setLang(next: Lang) {
  writeStored(KEY, next);
  location.reload();
}

/** `{0}`, `{1}` trong câu được thay bằng `values`. */
export function translate(to: Lang, text: string, ...values: (string | number)[]): string {
  const found = to === "en" && Object.hasOwn(en, text) ? en[text] : text;
  const filled = found.replace(/\{(\d+)\}/g, (all, i) => String(values[+i] ?? all));
  return to === "en" ? singular(filled) : filled;
}

/** "1 items" thành "1 item". */
const singular = (text: string) => text.replace(/(?<![\d.,])1 (item|file|folder)s\b/g, "1 $1");

export const t = (text: string, ...values: (string | number)[]) => translate(lang, text, ...values);

/** Câu do phần Rust viết (lỗi, câu báo): có phần thay đổi thì khớp theo mẫu; nhiều câu nối bằng "·". */
export function translateMessage(to: Lang, message: string): string {
  if (to !== "en") return message;
  return singular(message
    .split(" · ")
    .map((part) => {
      if (Object.hasOwn(en, part)) return en[part];
      for (const [pattern, english] of patterns) {
        const found = pattern.exec(part);
        if (found) return english.replace(/\{(\d+)\}/g, (all, i) => found[+i + 1] ?? all);
      }
      return part;
    })
    .join(" · "));
}

export const tm = (message: string) => translateMessage(lang, message);

/** Đánh dấu một câu trong bảng dựng sẵn; nơi hiện ra gọi `t()` trên giá trị đó. */
export const msg = (text: string) => text;
