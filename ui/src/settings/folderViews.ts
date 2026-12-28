/** Kiểu xem, cách sắp và cách nhóm của từng thư mục, nhớ qua lần mở sau. */
import type { SortKey } from "../ipc";
import { isLayout, type Layout } from "../listing/layouts";

const KEY = "sfe.views";
/** Số thư mục được nhớ; đầy thì bỏ thư mục đổi lâu nhất. */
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
  try {
    const read = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    return read && typeof read === "object" ? read : {};
  } catch {
    return {};
  }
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
  try {
    localStorage.setItem(KEY, JSON.stringify(saved));
  } catch {
    // đầy hoặc bị chặn: lần sau về mặc định
  }
}
