import { useRef, useState } from "react";
import type { SortKey } from "../ipc";
import { goBack, goForward, type History, type Place, push, startAt, update } from "../nav/useHistory";
import type { Mode } from "../nav/TopBar";

/** Cách xem của một tab, giữ lại lúc tab không hiện. */
export interface Kept {
  key: SortKey;
  desc: boolean;
  showHidden: boolean;
  filter: string;
  mode: Mode;
  mapFilter: string;
  /** Tên các mục đang chọn; `id` đổi sau mỗi lần đọc. */
  names: string[];
  top: number;
}

export interface Tab {
  id: number;
  history: History;
  kept: Kept;
}

export const fresh: Kept = { key: "name", desc: false, showHidden: false, filter: "", mode: "list", mapFilter: "", names: [], top: 0 };

export function useTabs(initialPath: string) {
  const next = useRef(1);
  const [state, set] = useState(() => ({ tabs: [{ id: 1, history: startAt(initialPath), kept: fresh }] as Tab[], active: 1 }));
  const now = state.tabs.find((t) => t.id === state.active)!.history;

  /** Đổi lịch sử của tab đang xem, tính lúc áp dụng nên đi đúng tab dù đang chờ chuyển. */
  const step = (change: (h: History) => History) =>
    set((s) => ({ ...s, tabs: s.tabs.map((t) => (t.id === s.active ? { ...t, history: change(t.history) } : t)) }));

  return {
    tabs: state.tabs,
    active: state.active,
    history: {
      path: now.now.path,
      search: now.now.search,
      canBack: now.back.length > 0,
      canForward: now.forward.length > 0,
      push: (path: string) => step((h) => push(h, path)),
      update: (search: Place["search"]) => step((h) => update(h, search)),
      back: () => step(goBack),
      forward: () => step(goForward),
    },
    /** Thêm tab, chưa chuyển sang. */
    add(path: string, kept: Partial<Kept> = {}): Tab {
      const tab = { id: ++next.current, history: startAt(path), kept: { ...fresh, ...kept } };
      set((s) => ({ ...s, tabs: [...s.tabs, tab] }));
      return tab;
    },
    /** Cất cách xem vào tab đang xem rồi chuyển sang `id`. */
    activate(id: number, keep: Kept) {
      set((s) => ({ active: id, tabs: s.tabs.map((t) => (t.id === s.active ? { ...t, kept: keep } : t)) }));
    },
    remove(id: number) {
      set((s) => (s.tabs.length < 2 || id === s.active ? s : { ...s, tabs: s.tabs.filter((t) => t.id !== id) }));
    },
  };
}
