import { msg } from "../i18n";

export const LABELS = [
  ["red", msg("Đỏ")],
  ["orange", msg("Cam")],
  ["yellow", msg("Vàng")],
  ["green", msg("Lục")],
  ["blue", msg("Lam")],
  ["purple", msg("Tím")],
] as const;

/** Khóa nhãn trong cài đặt: đường dẫn viết thường, không có `\` ở cuối. */
export const labelKey = (path: string) => path.replace(/\\+$/, "").toLowerCase();
