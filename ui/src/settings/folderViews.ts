/** Per-folder view mode, sort, and grouping, persisted across sessions. */
import type { SortKey } from "../ipc";
import { readStored, writeStored } from "../lib/store";
import { isLayout, type Layout } from "../listing/layouts";

const KEY = "sfe.views";
/** Max remembered folders; evicts the least recently changed when full. */
const KEPT = 500;
const SORTS: unknown[] = ["name", "modified", "created", "size", "type"];

export interface FolderView {
  layout: Layout;
  key: SortKey;
  desc: boolean;
  group?: SortKey;
}

export const DEFAULT_VIEW: FolderView = { layout: "details", key: "name", desc: false };

function all(): Record<string, Partial<FolderView>> {
  const read = readStored(KEY);
  return read && typeof read === "object" ? (read as Record<string, Partial<FolderView>>) : {};
}

export function folderView(path: string): FolderView | undefined {
  const saved = all()[path.toLowerCase()];
  if (!saved) return;
  return {
    layout: isLayout(saved.layout) ? saved.layout : "details",
    key: SORTS.includes(saved.key) ? saved.key! : "name",
    desc: saved.desc === true,
    group: SORTS.includes(saved.group) ? saved.group : undefined,
  };
}

export function rememberView(path: string, view: FolderView) {
  const saved = all();
  const key = path.toLowerCase();
  delete saved[key];
  saved[key] = view;
  const names = Object.keys(saved);
  for (const old of names.slice(0, Math.max(0, names.length - KEPT))) delete saved[old];
  writeStored(KEY, saved);
}
