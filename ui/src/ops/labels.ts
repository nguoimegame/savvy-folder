import { msg } from "../i18n";

export const LABELS = [
  ["red", msg("Đỏ")],
  ["orange", msg("Cam")],
  ["yellow", msg("Vàng")],
  ["green", msg("Lục")],
  ["blue", msg("Lam")],
  ["purple", msg("Tím")],
] as const;

/** Label key in settings: lowercase path without a trailing `\`. */
export const labelKey = (path: string) => path.replace(/\\+$/, "").toLowerCase();
