import type { Entry } from "./Menu";

/** Lệnh ẩn được trong menu của file, thư mục. "Menu Windows đầy đủ…" không có ở đây vì luôn hiện. */
export const ITEM_COMMANDS = [
  { id: "open", label: "Mở" },
  { id: "newTab", label: "Mở trong tab mới" },
  { id: "newWindow", label: "Mở trong cửa sổ mới" },
  { id: "pin", label: "Ghim vào cột trái" },
  { id: "favorite", label: "Thêm vào Yêu thích" },
  { id: "cut", label: "Cắt" },
  { id: "copy", label: "Sao chép" },
  { id: "pasteInto", label: "Dán vào thư mục này" },
  { id: "rename", label: "Đổi tên" },
  { id: "compress", label: "Nén thành ZIP" },
  { id: "extract", label: "Giải nén" },
  { id: "delete", label: "Xóa" },
  { id: "properties", label: "Thuộc tính" },
  { id: "others", label: "Ứng dụng khác" },
] as const;

/** Lệnh ẩn được trong menu của vùng trống. */
export const BLANK_COMMANDS = [
  { id: "paste", label: "Dán" },
  { id: "newFolder", label: "Thư mục mới" },
  { id: "newText", label: "Tệp văn bản mới" },
  { id: "newTypes", label: "Loại tệp mới khác (Word, Excel…)" },
  { id: "shortcut", label: "Lối tắt" },
] as const;

export type MenuCommand = (typeof ITEM_COMMANDS)[number]["id"] | (typeof BLANK_COMMANDS)[number]["id"];

const KNOWN: ReadonlySet<unknown> = new Set([...ITEM_COMMANDS, ...BLANK_COMMANDS].map((c) => c.id));

/** Danh sách lệnh bị ẩn đọc từ bộ nhớ, bỏ thứ không hiểu. */
export const readHidden = (saved: unknown): MenuCommand[] =>
  Array.isArray(saved) ? [...new Set(saved)].filter((id): id is MenuCommand => KNOWN.has(id)) : [];

/** Bỏ các lệnh bị ẩn, cùng những vạch ngăn không còn ngăn gì. */
export function visibleEntries(entries: Entry[], hidden: readonly MenuCommand[]): Entry[] {
  const kept = entries.filter((e) => e === "-" || !e.id || !hidden.includes(e.id));
  return kept.filter((e, i) => e !== "-" || (i > 0 && kept[i - 1] !== "-" && kept.slice(i + 1).some((next) => next !== "-")));
}
