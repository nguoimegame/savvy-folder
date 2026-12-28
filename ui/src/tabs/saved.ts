import type { SortKey } from "../ipc";

const KEY = "sfe.tabs";

export interface SavedTab {
  path: string;
  key: SortKey;
  desc: boolean;
  showHidden: boolean;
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
        path: t.path,
        key: t.key === "size" || t.key === "modified" || t.key === "type" ? t.key : "name",
        desc: t.desc === true,
        showHidden: t.showHidden === true,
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
