import { isLayout, type Layout } from "../listing/layouts";
import type { SortKey } from "../ipc";
import { HOME } from "../nav/path";

const KEY = "sfe.tabs";

export interface SavedTab {
  path: string;
  key: SortKey;
  desc: boolean;
  showHidden: boolean;
  layout?: Layout;
}
export interface Saved {
  active: number;
  tabs: SavedTab[];
}

export function load(): Saved | undefined {
  try {
    const read = JSON.parse(localStorage.getItem(KEY) ?? "null");
    const tabs: SavedTab[] = (read?.tabs ?? [])
      .filter((t: SavedTab) => typeof t?.path === "string" && t.path)
      .map((t: SavedTab) => ({
        // Hai trang đã bỏ: tab lưu từ bản cũ thì về Home.
        path: t.path === "sfe:pc" || t.path === "sfe:libraries" ? HOME : t.path,
        key: t.key === "size" || t.key === "modified" || t.key === "type" ? t.key : "name",
        desc: t.desc === true,
        showHidden: t.showHidden === true,
        ...(isLayout(t.layout) && t.layout !== "details" ? { layout: t.layout } : {}),
      }));
    if (!tabs.length) return;
    return { tabs, active: tabs[read.active] ? read.active : 0 };
  } catch {
    return; // chuỗi hỏng thì coi như chưa lưu
  }
}

export function save(saved: Saved) {
  try {
    localStorage.setItem(KEY, JSON.stringify(saved));
  } catch {
    // đầy hoặc bị chặn: lần sau mở một tab như thường
  }
}
