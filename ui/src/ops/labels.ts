export const LABELS = [
  ["red", "Đỏ"],
  ["orange", "Cam"],
  ["yellow", "Vàng"],
  ["green", "Lục"],
  ["blue", "Lam"],
  ["purple", "Tím"],
] as const;

/** Khóa nhãn trong cài đặt: đường dẫn viết thường, không có `\` ở cuối. */
export const labelKey = (path: string) => path.replace(/\\+$/, "").toLowerCase();
