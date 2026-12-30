import { t } from "../i18n";

/**
 * List view modes. `cell` is the cell width for multi-column layouts; omitted means one item per
 * row.
 */
export const LAYOUTS = {
  details: { label: t("Chi tiết"), height: 37, cell: 0, icon: 16, digit: "6" },
  compact: { label: t("Gọn"), height: 27, cell: 0, icon: 16, digit: "9" },
  list: { label: t("Danh sách nhiều cột"), height: 30, cell: 240, icon: 16, digit: "5" },
  medium: { label: t("Icon vừa"), height: 112, cell: 112, icon: 48, digit: "3" },
  large: { label: t("Icon lớn"), height: 156, cell: 148, icon: 96, digit: "2" },
  xlarge: { label: t("Icon rất lớn"), height: 300, cell: 288, icon: 256, digit: "1" },
  tiles: { label: t("Ô"), height: 68, cell: 280, icon: 48, digit: "7" },
  content: { label: t("Nội dung"), height: 58, cell: 0, icon: 32, digit: "8" },
} as const;

export type Layout = keyof typeof LAYOUTS;

export const isLayout = (value: unknown): value is Layout => typeof value === "string" && value in LAYOUTS;
/** The two modes with a column header row. */
export const hasColumns = (layout: Layout) => layout === "details" || layout === "compact";
/** View modes large enough to render file thumbnails instead of icons. */
export const drawsContent = (layout: Layout) => LAYOUTS[layout].icon >= 32;
