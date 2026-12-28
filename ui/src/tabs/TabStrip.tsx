import { crumbs, HOME } from "../nav/path";
import type { Tab } from "./useTabs";

export function TabStrip({ tabs, active, onPick, onClose, onNew }: {
  tabs: Tab[];
  active: number;
  onPick(tab: Tab): void;
  onClose(tab: Tab): void;
  onNew(): void;
}) {
  return (
    <div className="tabs" role="tablist" aria-label="Tab">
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
              onClick={() => onPick(tab)}
              // Nút giữa mặc định bật cuộn tự động của WebView2.
              onMouseDown={(e) => e.button === 1 && e.preventDefault()}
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
