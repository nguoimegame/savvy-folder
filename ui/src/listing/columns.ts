import { t } from "../i18n";
import { DATE_WIDTH } from "./format";
import type { SortKey } from "../ipc";

/** Columns other than Name. `sort` marks sortable columns. */
export const COLUMNS = {
  modified: { label: t("Sửa lần cuối"), width: DATE_WIDTH, sort: "modified" },
  created: { label: t("Ngày tạo"), width: DATE_WIDTH, sort: "created" },
  type: { label: t("Loại"), width: 140, sort: "type" },
  size: { label: t("Dung lượng"), width: 104, sort: "size" },
  dimensions: { label: t("Kích thước ảnh"), width: 132, sort: "dimensions" },
  author: { label: t("Tác giả"), width: 140, sort: "author" },
} satisfies Record<string, { label: string; width: number; sort: SortKey | undefined }>;

export type ColumnId = keyof typeof COLUMNS;
export interface Column {
  id: ColumnId;
  width: number;
}

export const DEFAULT_COLUMNS: Column[] = (["modified", "type", "size"] as const).map((id) => ({ id, width: COLUMNS[id].width }));
export const MIN_WIDTH = 60;

/** Load saved column list; fall back to defaults if corrupted. */
export function readColumns(saved: unknown): Column[] {
  if (!Array.isArray(saved)) return DEFAULT_COLUMNS;
  const seen = new Set<string>();
  return saved.flatMap((c) => {
    if (!c || !(c.id in COLUMNS) || seen.has(c.id)) return [];
    seen.add(c.id);
    const id = c.id as ColumnId;
    return [{ id, width: typeof c.width === "number" ? Math.max(MIN_WIDTH, c.width) : COLUMNS[id].width }];
  });
}

/** Move column `id` to the position of `target`. */
export function moveColumn(columns: Column[], id: ColumnId, target: ColumnId): Column[] {
  const moved = columns.find((c) => c.id === id);
  const at = columns.findIndex((c) => c.id === target);
  if (!moved || at < 0 || id === target) return columns;
  const rest = columns.filter((c) => c !== moved);
  rest.splice(at, 0, moved);
  return rest;
}
