import { useEffect, useRef } from "react";
import type { Ipc, SfeError, WebArea, WebSite } from "../ipc";
import { useLatest } from "../lib/hooks";
import type { WEBSITES } from "./path";

/** The website is a native window and always covers HTML, so it hides while one of these overlaps. */
const OVERLAYS = '[role="dialog"], [role="menu"], [role="listbox"], .search [role="alert"]';

const overlaps = (a: DOMRect, b: DOMRect) => b.width > 0 && b.height > 0 && a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;

/** Where to place the website, in physical pixels; undefined while it must be hidden. */
function areaOf(box: HTMLElement): WebArea | undefined {
  const rect = box.getBoundingClientRect();
  if ([...document.querySelectorAll(OVERLAYS)].some((over) => overlaps(rect, over.getBoundingClientRect()))) return undefined;
  const scale = window.devicePixelRatio || 1;
  const [x, y] = [Math.round(rect.left * scale), Math.round(rect.top * scale)];
  return { x, y, width: Math.round(rect.right * scale) - x, height: Math.round(rect.bottom * scale) - y, radius: Math.round((parseFloat(getComputedStyle(box).borderTopLeftRadius) || 0) * scale) };
}

/**
 * Calls for one site run one after another: a late "show" must not land after "hide", nor "close"
 * before the "show" it is meant to undo, which would leave a hidden window behind.
 */
const queues = new Map<WebSite, Promise<void>>();
const inOrder = (site: WebSite, call: () => Promise<void>) => {
  const done = (queues.get(site) ?? Promise.resolve()).then(call);
  queues.set(site, done.catch(() => {}));
  return done;
};
export const closeWebsite = (ipc: Ipc, site: WebSite) => void inOrder(site, () => ipc.webClose(site)).catch(() => {});

/** Google Drive or OneDrive, laid over an empty box in the main pane. */
export function WebPage({ ipc, website: { site, label }, reload, onError }: { ipc: Ipc; website: (typeof WEBSITES)[number]; reload: number; onError(message: string): void }) {
  const box = useRef<HTMLElement>(null);
  const fail = useLatest((e: SfeError) => onError(e.message));
  /** The last attempt to show the site failed, so there may be nothing to reload. */
  const failed = useRef(false);
  const again = useRef(() => {});

  useEffect(() => {
    let last: string | undefined;
    const send = (call: () => Promise<void>) => void inOrder(site, call).catch((e: SfeError) => fail.current(e));
    const place = () => {
      const area = areaOf(box.current!);
      const next = JSON.stringify(area ?? null);
      if (next === last) return;
      last = next;
      if (!area) return send(() => ipc.webHide(site));
      send(async () => {
        failed.current = true;
        await ipc.webShow(site, area);
        failed.current = false;
      });
    };
    again.current = () => {
      if (!failed.current) return send(() => ipc.webReload(site));
      last = undefined;
      place();
    };
    place();
    const resized = new ResizeObserver(place);
    resized.observe(box.current!);
    const changed = new MutationObserver(place);
    changed.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ["hidden", "style", "class"] });
    window.addEventListener("resize", place);
    return () => {
      resized.disconnect();
      changed.disconnect();
      window.removeEventListener("resize", place);
      send(() => ipc.webHide(site));
    };
  }, [ipc, site]);

  const first = useRef(reload);
  useEffect(() => {
    if (first.current !== reload) again.current();
    first.current = reload;
  }, [reload]);

  return <section className="web-page" aria-label={label} ref={box} />;
}
