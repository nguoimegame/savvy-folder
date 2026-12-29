import { type KeyboardEvent, type ReactNode, useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Icon, type IconName } from "../Icon";
import { rtl } from "../i18n";
import { useWindowEvent } from "../lib/hooks";
import type { MenuCommand } from "./commands";

export interface Point {
  x: number;
  y: number;
}
export interface Command {
  /** Có thì người dùng ẩn được lệnh này trong Cài đặt. */
  id?: MenuCommand;
  label: string;
  icon?: IconName;
  /** Icon của app khác, dạng `data:`. */
  image?: string | null;
  /** Phím tắt, chỉ để đọc. */
  keys?: string;
  disabled?: boolean;
  checked?: boolean;
  run?(): void;
  /** Menu con; chuỗi là lời thay cho danh sách (đang tải, lỗi, trống). */
  items?: Entry[] | string;
}
export type Entry = Command | "-";

/** Lề tối thiểu tới mép cửa sổ. */
const MARGIN = 4;
/** Rê chéo sang menu con thường lướt qua mục bên dưới: chờ một chút rồi mới đổi. */
const HOVER_MS = 120;

/** Vị trí của một khung rộng `size`, bắt đầu ở `start`, hoặc kết thúc ở `end` khi hết chỗ. */
export function place(start: number, end: number, size: number, room: number): number {
  const at = start + size <= room - MARGIN ? start : end - size;
  return Math.max(MARGIN, Math.min(at, room - MARGIN - size));
}

/** Như `place`, cho giao diện viết từ phải sang trái: ưu tiên khung kết thúc ở `end`. */
export function placeBack(start: number, end: number, size: number): number {
  return Math.max(MARGIN, end - size >= MARGIN ? end - size : start);
}

interface PanelProps {
  label: string;
  entries: Entry[] | string;
  /** Khung chọn chỗ bắt đầu ở `left`, `top`; hết chỗ thì kết thúc ở `right`, `bottom`. */
  anchor: { left: number; right: number; top: number; bottom: number };
  /** Mở bằng phím thì vào luôn mục đầu. */
  enter?: boolean;
  /** Đóng cả menu, trước khi chạy lệnh. */
  close(): void;
  /** Lùi về menu cha; không có thì đây là menu ngoài cùng. */
  leave?(): void;
}

function Panel({ label, entries, anchor, enter, close, leave }: PanelProps) {
  const box = useRef<HTMLDivElement>(null);
  const [at, setAt] = useState<{ left: number; top: number }>();
  const [open, setOpen] = useState<{ index: number; enter: boolean; anchor: PanelProps["anchor"] }>();
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const buttons = () => [...box.current!.querySelectorAll<HTMLButtonElement>("button:not(:disabled)")];

  // Đo trước khi vẽ để menu không hiện sai chỗ rồi nhảy. Menu con đổi cỡ khi nạp xong thì đo lại.
  useLayoutEffect(() => {
    const { offsetWidth, offsetHeight } = box.current!;
    setAt({
      left: rtl ? placeBack(anchor.left, anchor.right, offsetWidth) : place(anchor.left, anchor.right, offsetWidth, window.innerWidth),
      top: place(anchor.top, anchor.bottom, offsetHeight, window.innerHeight),
    });
  }, [entries.length, typeof entries, anchor.left, anchor.right, anchor.top, anchor.bottom]);

  useEffect(() => {
    if (leave && !enter) return;
    // Menu con còn đang tải thì chưa có mục nào: đứng ở khung, có mục thì vào mục đầu.
    const first = enter ? buttons()[0] : undefined;
    if (first) first.focus();
    else box.current!.focus();
  }, [enter, typeof entries]);
  useEffect(() => () => clearTimeout(timer.current), []);

  const expand = (index: number, button: HTMLElement, enter: boolean) => {
    clearTimeout(timer.current);
    const { left, right, top, bottom } = button.getBoundingClientRect();
    // Lệch 5 px (viền và lề của khung) để mục đầu ngang hàng với mục cha.
    setOpen({ index, enter, anchor: { left: right, right: left, top: top - 5, bottom: bottom + 5 } });
  };
  const hover = (index: number, button: HTMLElement, item: Command) => {
    if (!item.disabled) button.focus({ preventScroll: true });
    clearTimeout(timer.current);
    if (open?.index === index) return;
    timer.current = setTimeout(() => (item.items && !item.disabled ? expand(index, button, false) : setOpen(undefined)), HOVER_MS);
  };
  const back = () => {
    setOpen(undefined);
    box.current?.querySelector<HTMLElement>("[aria-expanded=true]")?.focus();
  };

  const keys = (e: KeyboardEvent) => {
    const list = buttons();
    const now = list.indexOf(document.activeElement as HTMLButtonElement);
    const go = (to: number) => list[(to + list.length) % list.length]?.focus();
    if (e.key === "ArrowDown") go(now + 1);
    else if (e.key === "ArrowUp") go(now < 0 ? -1 : now - 1);
    else if (e.key === "Home") go(0);
    else if (e.key === "End") go(-1);
    else if (e.key === (rtl ? "ArrowLeft" : "ArrowRight")) {
      if (list[now]?.getAttribute("aria-haspopup")) expand(Number(list[now].dataset.index), list[now], true);
    } else if (e.key === (rtl ? "ArrowRight" : "ArrowLeft")) leave?.();
    else if (e.key === "Escape") (leave ?? close)();
    else if (e.key === "Tab") close();
    // Enter và Space để nút tự bấm, nhưng không cho danh sách phía sau nghe thấy.
    else if (e.key === "Enter" || e.key === " ") return e.stopPropagation();
    else {
      // Menu đang mở thì không phím nào tới được danh sách; Ctrl A còn bôi đen cả trang.
      e.stopPropagation();
      if (e.ctrlKey && e.key.toLowerCase() === "a") e.preventDefault();
      return;
    }
    e.preventDefault();
    e.stopPropagation();
  };

  const row = (item: Command, index: number): ReactNode => (
    <button
      key={index}
      type="button"
      role="menuitem"
      data-index={index}
      tabIndex={-1}
      disabled={item.disabled}
      aria-label={item.label}
      aria-keyshortcuts={item.keys?.replace("Ctrl ", "Control+")}
      aria-haspopup={item.items ? "menu" : undefined}
      aria-expanded={item.items ? open?.index === index : undefined}
      onMouseEnter={(e) => hover(index, e.currentTarget, item)}
      onClick={(e) => {
        // `detail` là 0 khi bấm bằng phím.
        if (item.items) return expand(index, e.currentTarget, e.detail === 0);
        close();
        item.run?.();
      }}
    >
      <span className="popup-icon">{item.checked ? <Icon name="check" /> : item.image ? <img src={item.image} alt="" /> : item.icon && <Icon name={item.icon} />}</span>
      <span className="popup-label">{item.label}</span>
      {item.keys && <kbd>{item.keys}</kbd>}
      {item.items && <Icon name="right" className="popup-more" />}
    </button>
  );
  const parent = open && typeof entries !== "string" ? entries[open.index] : undefined;
  return (
    <>
      <div
        ref={box}
        className="popup"
        role="menu"
        aria-label={label}
        tabIndex={-1}
        // Không ẩn trong lúc chờ đo: phần tử ẩn thì không nhận được con trỏ.
        style={at ?? { left: 0, top: 0 }}
        onKeyDown={keys}
        // Rê từ mục cha sang menu con thì thôi hẹn đổi menu.
        onMouseLeave={() => clearTimeout(timer.current)}
      >
        {typeof entries === "string" ? (
          <p>{entries}</p>
        ) : (
          entries.map((entry, index) => (entry === "-" ? <hr key={index} /> : row(entry, index)))
        )}
      </div>
      {parent && parent !== "-" && parent.items && (
        <Panel key={open!.index} label={parent.label} entries={parent.items} anchor={open!.anchor} enter={open!.enter} close={close} leave={back} />
      )}
    </>
  );
}

/** Menu bật lên tại `at`, theo theme của app. Lệnh chạy sau khi menu đóng và trả con trỏ về chỗ cũ. */
export function Menu({ at, label, entries, onClose }: { at: Point; label: string; entries: Entry[] | string; onClose(): void }) {
  const root = useRef<HTMLDivElement>(null);
  const before = useRef(document.activeElement as HTMLElement | null);
  const outside = (e: Event) => !root.current?.contains(e.target as Node) && onClose();
  useWindowEvent("mousedown", outside, { capture: true });
  useWindowEvent("wheel", outside, { capture: true, passive: true });
  useWindowEvent("resize", onClose);
  useWindowEvent("blur", onClose);
  const close = () => {
    before.current?.focus({ preventScroll: true });
    onClose();
  };
  // Ra hẳn `body`: khung kính mờ làm lệch vị trí `fixed` của phần tử bên trong.
  return createPortal(
    <div ref={root}>
      <Panel label={label} entries={entries} anchor={{ left: at.x, right: at.x, top: at.y, bottom: at.y }} close={close} />
    </div>,
    document.body,
  );
}
