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
  /** When set, the user can hide this command in Settings. */
  id?: MenuCommand;
  label: string;
  icon?: IconName;
  /** Another app's icon, in `data:` format. */
  image?: string | null;
  /** Keyboard shortcut, display-only. */
  keys?: string;
  disabled?: boolean;
  checked?: boolean;
  run?(): void;
  /** Submenu; a string replaces the list (loading, error, empty). */
  items?: Entry[] | string;
}
export type Entry = Command | "-";

/** Minimum margin to the window edge. */
const MARGIN = 4;
/** Moving diagonally to a submenu often crosses the item below: wait briefly before switching. */
const HOVER_MS = 120;

/** Position of a box of size `size`, starting at `start`, or ending at `end` when out of room. */
export function place(start: number, end: number, size: number, room: number): number {
  const at = start + size <= room - MARGIN ? start : end - size;
  return Math.max(MARGIN, Math.min(at, room - MARGIN - size));
}

/** Like `place`, for right-to-left UI: prefers ending the box at `end`. */
export function placeBack(start: number, end: number, size: number): number {
  return Math.max(MARGIN, end - size >= MARGIN ? end - size : start);
}

interface PanelProps {
  label: string;
  entries: Entry[] | string;
  /** The box is placed starting at `left`, `top`, or ending at `right`, `bottom` when out of room. */
  anchor: { left: number; right: number; top: number; bottom: number };
  /** When opened by keyboard, focus the first item immediately. */
  enter?: boolean;
  /** Close the entire menu before running the command. */
  close(): void;
  /** Return to the parent menu; omitted for the root menu. */
  leave?(): void;
}

function Panel({ label, entries, anchor, enter, close, leave }: PanelProps) {
  const box = useRef<HTMLDivElement>(null);
  const [at, setAt] = useState<{ left: number; top: number }>();
  const [open, setOpen] = useState<{ index: number; enter: boolean; anchor: PanelProps["anchor"] }>();
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const buttons = () => [...box.current!.querySelectorAll<HTMLButtonElement>("button:not(:disabled)")];

  // Measure before painting so the menu doesn't appear in the wrong spot and jump. Remeasure when a
  // submenu resizes after loading.
  useLayoutEffect(() => {
    const { offsetWidth, offsetHeight } = box.current!;
    setAt({
      left: rtl ? placeBack(anchor.left, anchor.right, offsetWidth) : place(anchor.left, anchor.right, offsetWidth, window.innerWidth),
      top: place(anchor.top, anchor.bottom, offsetHeight, window.innerHeight),
    });
  }, [entries.length, typeof entries, anchor.left, anchor.right, anchor.top, anchor.bottom]);

  useEffect(() => {
    if (leave && !enter) return;
    // A loading submenu has no items yet: focus the container, then move to the first item once ready.
    const first = enter ? buttons()[0] : undefined;
    if (first) first.focus();
    else box.current!.focus();
  }, [enter, typeof entries]);
  useEffect(() => () => clearTimeout(timer.current), []);

  const expand = (index: number, button: HTMLElement, enter: boolean) => {
    clearTimeout(timer.current);
    const { left, right, top, bottom } = button.getBoundingClientRect();
    // Offset by 5 px (container border and padding) so the first item aligns with its parent item.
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
    // Let Enter and Space trigger the button itself, but prevent the list behind it from seeing them.
    else if (e.key === "Enter" || e.key === " ") return e.stopPropagation();
    else {
      // While the menu is open, no keys should reach the list; Ctrl A would also select the whole page.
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
        // `detail` is 0 when triggered by keyboard.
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
        // Do not hide while waiting to measure: hidden elements cannot receive focus.
        style={at ?? { left: 0, top: 0 }}
        onKeyDown={keys}
        // Cancel the pending menu switch when moving from the parent item into the submenu.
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

/** Popup menu at `at` using the app theme. Commands run after closing and restoring focus. */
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
  // Render directly in `body`: frosted glass containers offset `fixed` descendants.
  return createPortal(
    <div ref={root}>
      <Panel label={label} entries={entries} anchor={{ left: at.x, right: at.x, top: at.y, bottom: at.y }} close={close} />
    </div>,
    document.body,
  );
}
