import { isLayout, type Layout } from "../listing/layouts";
import type { SortKey } from "../ipc";
import { readStored, writeStored } from "../lib/store";
import { HOME } from "../nav/path";

const KEY = "sfe.tabs";

interface SavedTab {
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
  const read = readStored(KEY) as Partial<Saved> | undefined;
  const tabs = (Array.isArray(read?.tabs) ? read.tabs : [])
    .filter((t) => typeof t?.path === "string" && t.path)
    .map((t): SavedTab => ({
      // Two removed pages: tabs saved from older versions fall back to Home.
      path: t.path === "sfe:pc" || t.path === "sfe:libraries" ? HOME : t.path,
      key: t.key === "size" || t.key === "modified" || t.key === "type" ? t.key : "name",
      desc: t.desc === true,
      showHidden: t.showHidden === true,
      ...(isLayout(t.layout) && t.layout !== "details" ? { layout: t.layout } : {}),
    }));
  if (!tabs.length) return;
  const active = read?.active ?? 0;
  return { tabs, active: tabs[active] ? active : 0 };
}

export const save = (saved: Saved | undefined) => writeStored(KEY, saved ?? null);

/** `now` added after the tabs of `before` that it does not already contain. */
export function joined(before: Saved | undefined, now: Saved): Saved {
  const open = new Set(now.tabs.map((t) => t.path));
  const others = (before?.tabs ?? []).filter((t) => !open.has(t.path));
  return { tabs: [...others, ...now.tabs], active: others.length + now.active };
}
