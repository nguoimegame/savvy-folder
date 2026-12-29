import { type MouseEvent, useEffect, useRef, useState } from "react";
import { rtl, t } from "../i18n";
import { Backdrop } from "../decor/Backdrop";
import { Icon, type IconName } from "../Icon";
import { BIN, crumbs, GALLERY, HOME, NET } from "../nav/path";
import type { Ipc, SfeError } from "../ipc";
import { useWindowEvent } from "../lib/hooks";
import type { Tab } from "./useTabs";

/** Thả thấp hơn thanh tab chừng này thì tách thành cửa sổ mới. */
const TEAR = 60;

const PAGES = new Map<string, IconName>([[HOME, "home"], [BIN, "trash"], [NET, "apps"], [GALLERY, "image"]]);
const KNOWN = new Map<string, IconName>([["documents", "doc"], ["pictures", "image"], ["music", "audio"], ["videos", "video"], ["desktop", "app"]]);

/** Icon của tab như File Explorer: trang riêng, ổ đĩa, thư mục quen thuộc của người dùng (cả khi nằm trong OneDrive), còn lại là thư mục. */
function iconOf(path: string): IconName {
  if (/^[a-z]:\\?$/i.test(path)) return "drive";
  const known = /^[a-z]:\\users\\[^\\]+\\(?:onedrive[^\\]*\\)?([^\\]+)\\?$/i.exec(path)?.[1].toLowerCase();
  return PAGES.get(path) ?? KNOWN.get(known ?? "") ?? "folder";
}

/** Ba nút của cửa sổ, vì cửa sổ không có thanh tiêu đề của Windows. */
function Caption({ ipc, onError }: { ipc: Ipc; onError(e: SfeError): void }) {
  const [large, setLarge] = useState(false);
  // Phóng to còn có thể do nhấp đúp, Win + mũi tên hay kéo lên mép, nên hỏi lại mỗi khi đổi cỡ.
  const ask = () => void ipc.isMaximized().then(setLarge, () => {});
  useEffect(ask, [ipc]);
  useWindowEvent("resize", ask);
  const name = t(large ? "Thu về" : "Phóng to");
  return (
    <div className="caption">
      <button type="button" aria-label={t("Thu nhỏ")} title={t("Thu nhỏ")} onClick={() => void ipc.minimizeWindow().catch(onError)}>
        <Icon name="minimize" />
      </button>
      <button type="button" aria-label={name} title={name} onClick={() => void ipc.toggleMaximize().catch(onError)}>
        <Icon name={large ? "restore" : "maximize"} />
      </button>
      <button type="button" className="quit" aria-label={t("Đóng cửa sổ")} title={t("Đóng (Alt F4)")} onClick={() => void ipc.closeWindow().catch(onError)}>
        <Icon name="close" />
      </button>
    </div>
  );
}

export function TabStrip({ art, ipc, tabs, active, onPick, onClose, onNew, onMove, onTear, onError }: {
  /** Mã theme, để vẽ hình của nó ở chỗ trống. */
  art?: string;
  ipc: Ipc;
  tabs: Tab[];
  active: number;
  onPick(tab: Tab): void;
  onClose(tab: Tab): void;
  onNew(): void;
  onMove(id: number, to: number): void;
  onTear(tab: Tab): void;
  onError(e: SfeError): void;
}) {
  const strip = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLDivElement>(null);
  // Nhiều tab thì danh sách cuộn; tab đang mở luôn phải thấy được.
  useEffect(() => {
    list.current?.querySelector('[aria-selected="true"]')?.parentElement?.scrollIntoView?.({ block: "nearest", inline: "nearest" });
  }, [active, tabs.length]);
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
    // Cửa sổ không có thanh tiêu đề của Windows: chỗ trống của dải này là nơi kéo cửa sổ.
    <div className="tabs" ref={strip} data-tauri-drag-region="">
      <div className="tab-list" role="tablist" aria-label="Tab" ref={list} onWheel={(e) => void (e.currentTarget.scrollLeft += rtl ? -e.deltaY : e.deltaY)}>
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
                <Icon name={iconOf(path)} />
                <span>{label}</span>
              </button>
              <button type="button" className="close" aria-label={t("Đóng tab {0}", label)} title={t("Đóng tab (Ctrl W)")} onClick={() => onClose(tab)}>
                <Icon name="close" />
              </button>
            </span>
          );
        })}
      </div>
      <button type="button" className="add" aria-label={t("Tab mới")} title={t("Tab mới (Ctrl T)")} onClick={onNew}>
        +
      </button>
      <Backdrop id={art} />
      <Caption ipc={ipc} onError={onError} />
    </div>
  );
}
