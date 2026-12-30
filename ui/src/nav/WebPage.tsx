import { useEffect, useRef } from "react";
import { t } from "../i18n";
import type { Ipc, SfeError, WebArea } from "../ipc";
import { useLatest, usePolled } from "../lib/hooks";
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
  return { x, y, width: Math.round(rect.right * scale) - x, height: Math.round(rect.bottom * scale) - y };
}

/** Google Drive or OneDrive, laid over an empty box in the main pane. */
export function WebPage({ ipc, website: { site, label }, reload, onError }: { ipc: Ipc; website: (typeof WEBSITES)[number]; reload: number; onError(message: string): void }) {
  const box = useRef<HTMLDivElement>(null);
  const fail = useLatest((e: SfeError) => onError(e.message));
  const host = usePolled(() => ipc.webHost(site), 1000, false);

  useEffect(() => {
    let last: string | undefined;
    // Calls run one after another, so a late "show" never lands after "hide".
    let queue = Promise.resolve();
    const send = (call: () => Promise<void>) => void (queue = queue.then(call).catch((e: SfeError) => fail.current(e)));
    const place = () => {
      const area = areaOf(box.current!);
      const next = JSON.stringify(area ?? null);
      if (next === last) return;
      last = next;
      send(() => (area ? ipc.webShow(site, area) : ipc.webHide(site)));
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

  const command = (name: "back" | "reload") => void ipc.webCommand(site, name).catch((e: SfeError) => fail.current(e));
  const first = useRef(reload);
  useEffect(() => {
    if (first.current !== reload) command("reload");
    first.current = reload;
  }, [reload]);

  return (
    <section className="bin web" aria-label={label}>
      <div className="bin-actions">
        <button type="button" className="secondary" onClick={() => command("back")}>
          {t("Quay lại")}
        </button>
        <button type="button" className="secondary" onClick={() => command("reload")}>
          {t("Đọc lại")}
        </button>
        <span className="mute">{host || t("Đang tải…")}</span>
      </div>
      <div className="web-page" ref={box} />
    </section>
  );
}
