import { t } from "../i18n";
import type { Entry } from "./Menu";

/** Hideable commands in the file/folder menu. "Show more options…" is excluded (always shown). */
export const ITEM_COMMANDS = [
  { id: "open", label: t("Mở") },
  { id: "newTab", label: t("Mở trong tab mới") },
  { id: "newWindow", label: t("Mở trong cửa sổ mới") },
  { id: "pin", label: t("Ghim vào cột trái") },
  { id: "favorite", label: t("Thêm vào Yêu thích") },
  { id: "cut", label: t("Cắt") },
  { id: "copy", label: t("Sao chép") },
  { id: "pasteInto", label: t("Dán vào thư mục này") },
  { id: "moveTo", label: t("Chuyển đến") },
  { id: "compare", label: t("So sánh") },
  { id: "rename", label: t("Đổi tên") },
  { id: "suggestName", label: t("Gợi ý tên theo nội dung…") },
  { id: "compress", label: t("Nén thành ZIP") },
  { id: "extract", label: t("Giải nén") },
  { id: "delete", label: t("Xóa") },
  { id: "properties", label: t("Thuộc tính") },
  { id: "others", label: t("Ứng dụng khác") },
] as const;

/** Hideable commands in the background menu. */
export const BLANK_COMMANDS = [
  { id: "paste", label: t("Dán") },
  { id: "newFolder", label: t("Thư mục mới") },
  { id: "newText", label: t("Tệp văn bản mới") },
  { id: "newTypes", label: t("Loại tệp mới khác (Word, Excel…)") },
  { id: "shortcut", label: t("Lối tắt") },
] as const;

export type MenuCommand = (typeof ITEM_COMMANDS)[number]["id"] | (typeof BLANK_COMMANDS)[number]["id"];

const KNOWN: ReadonlySet<unknown> = new Set([...ITEM_COMMANDS, ...BLANK_COMMANDS].map((c) => c.id));

/** Hidden command list loaded from storage, dropping unrecognized entries. */
export const readHidden = (saved: unknown): MenuCommand[] =>
  Array.isArray(saved) ? [...new Set(saved)].filter((id): id is MenuCommand => KNOWN.has(id)) : [];

/** Remove hidden commands and any separators that no longer separate anything. */
export function visibleEntries(entries: Entry[], hidden: readonly MenuCommand[]): Entry[] {
  const kept = entries.filter((e) => e === "-" || !e.id || !hidden.includes(e.id));
  return kept.filter((e, i) => e !== "-" || (i > 0 && kept[i - 1] !== "-" && kept.slice(i + 1).some((next) => next !== "-")));
}
