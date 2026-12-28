import { type MouseEvent, useRef } from "react";
import { crumbs, HOME } from "../nav/path";
import type { Tab } from "./useTabs";

/** Thả thấp hơn thanh tab chừng này thì tách thành cửa sổ mới. */
const TEAR = 60;

export function TabStrip({ tabs, active, onPick, onClose, onNew, onMove, onTear }: {
  tabs: Tab[];
  active: number;
  onPick(tab: Tab): void;
  onClose(tab: Tab): void;
  onNew(): void;
  onMove(id: number, to: number): void;
  onTear(tab: Tab): void;
}) {
  const strip = useRef<HTMLDivElement>(null);
  // Kéo bằng sự kiện chuột: Tauri nhận kéo thả của Windows nên HTML5 drag không chạy.
  const hold = (e: MouseEvent, tab: Tab) => {
    if (e.button === 1) return e.preventDefault(); // Nút giữa mặc định bật cuộn tự động của WebView2.
    if (e.button !== 0) return;
    const drop = (up: globalThis.MouseEvent) => {
      window.removeEventListener("mouseup", drop);
      const over = (up.target as Element).closest?.<HTMLElement>("[data-tab]");
      if (over) onMove(tab.id, Number(over.dataset.tab));
      else if (up.clientY > strip.current!.getBoundingClientRect().bottom + TEAR || up.clientY < 0) onTear(tab);
    };
    window.addEventListener("mouseup", drop);
  };
  return (
    <div className="tabs" role="tablist" aria-label="Tab" ref={strip}>
      {tabs.map((tab) => {
        const path = tab.history.now.path;
        const label = crumbs(path).at(-1)?.label ?? path;
        return (
          <span key={tab.id} className={tab.id === active ? "tab current" : "tab"}>
            <button
              type="button"
              role="tab"
              aria-selected={tab.id === active}
              title={path}
              data-drop={path === HOME ? undefined : path}
              data-tab={tab.id}
              onClick={() => onPick(tab)}
              onMouseDown={(e) => hold(e, tab)}
              onAuxClick={(e) => e.button === 1 && onClose(tab)}
            >
              {label}
            </button>
            <button type="button" className="close" aria-label={`Đóng tab ${label}`} title="Đóng tab (Ctrl W)" onClick={() => onClose(tab)}>
              ×
            </button>
          </span>
        );
      })}
      <button type="button" className="add" aria-label="Tab mới" title="Tab mới (Ctrl T)" onClick={onNew}>
        +
      </button>
    </div>
  );
}
