import { useRef, useState } from "react";
import type { SortKey } from "../ipc";
import { goBack, goForward, type History, jump, type Place, push, startAt, update } from "../nav/useHistory";
import type { Mode } from "../nav/TopBar";
import type { Layout } from "../listing/layouts";
import type { Saved } from "./saved";

/** View state of a tab, preserved while the tab is hidden. */
export interface Kept {
  key: SortKey;
  desc: boolean;
  showHidden: boolean;
  filter: string;
  mode: Mode;
  mapFilter: string;
  layout: Layout;
  group?: SortKey;
  /** Names of selected items; `id` changes after each load. */
  names: string[];
  top: number;
}

export interface Tab {
  id: number;
  history: History;
  kept: Kept;
}

export const fresh: Kept = { key: "name", desc: false, showHidden: false, filter: "", mode: "list", mapFilter: "", layout: "details", names: [], top: 0 };

export function useTabs(initialPath: string, saved?: Saved) {
  const [state, set] = useState(() => {
    const from = saved?.tabs ?? [{ path: initialPath }];
    const tabs: Tab[] = from.map(({ path, ...kept }, i) => ({ id: i + 1, history: startAt(path), kept: { ...fresh, ...kept } }));
    return { tabs, active: (saved?.active ?? 0) + 1 };
  });
  const next = useRef(state.tabs.length);
  const shown = state.tabs.find((t) => t.id === state.active)!;
  const now = shown.history;

  /**
   * Update the active tab's history, evaluated on apply so it targets the right tab even while a
   * switch is pending.
   */
  const step = (change: (h: History) => History) =>
    set((s) => ({ ...s, tabs: s.tabs.map((t) => (t.id === s.active ? { ...t, history: change(t.history) } : t)) }));

  return {
    tabs: state.tabs,
    active: state.active,
    /** Saved view state of the active tab; only used on app startup. */
    kept: shown.kept,
    history: {
      path: now.now.path,
      search: now.now.search,
      canBack: now.back.length > 0,
      canForward: now.forward.length > 0,
      push: (path: string) => step((h) => push(h, path)),
      update: (search: Place["search"]) => step((h) => update(h, search)),
      back: () => step(goBack),
      forward: () => step(goForward),
      jump: (by: number) => step((h) => jump(h, by)),
      /** Past and forward locations, most recent first. */
      backList: [...now.back].reverse(),
      forwardList: now.forward,
    },
    /** Add a tab without switching to it. */
    add(path: string, kept: Partial<Kept> = {}): Tab {
      const tab = { id: ++next.current, history: startAt(path), kept: { ...fresh, ...kept } };
      set((s) => ({ ...s, tabs: [...s.tabs, tab] }));
      return tab;
    },
    /** Save view state into the active tab and switch to `id`. */
    activate(id: number, keep: Kept) {
      set((s) => ({ active: id, tabs: s.tabs.map((t) => (t.id === s.active ? { ...t, kept: keep } : t)) }));
    },
    /** Move tab `id` to the position of tab `to`. */
    move(id: number, to: number) {
      set((s) => {
        const moved = s.tabs.find((t) => t.id === id);
        const at = s.tabs.findIndex((t) => t.id === to);
        if (!moved || at < 0 || id === to) return s;
        const rest = s.tabs.filter((t) => t !== moved);
        rest.splice(at, 0, moved);
        return { ...s, tabs: rest };
      });
    },
    remove(id: number) {
      set((s) => (s.tabs.length < 2 || id === s.active ? s : { ...s, tabs: s.tabs.filter((t) => t.id !== id) }));
    },
  };
}
