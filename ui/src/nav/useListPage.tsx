import { type KeyboardEvent, type MouseEvent, useRef, useState } from "react";
import { type Entry, Menu, type Point } from "../menu/Menu";

/** Chọn bằng chuột và phím, mở và menu chuột phải cho các trang liệt kê ngoài bảng chính. */
export function useListPage({ keys, label, open, entries }: {
  /** Khóa của các dòng, theo thứ tự đang hiện. */
  keys: string[];
  label: string;
  /** Enter trên các dòng đang chọn. */
  open?(chosen: string[]): void;
  entries(chosen: string[]): Entry[];
}) {
  const [chosen, setChosen] = useState(new Set<string>());
  const [at, setAt] = useState<Point>();
  const table = useRef<HTMLTableElement>(null);
  /** Dòng con trỏ đang đứng và dòng bắt đầu dải chọn. */
  const cursor = useRef<string>(undefined);
  const anchor = useRef<string>(undefined);

  const inOrder = keys.filter((k) => chosen.has(k));
  const rowAt = (key: string) => table.current?.querySelectorAll<HTMLElement>("tbody tr")[keys.indexOf(key)];
  const range = (to: string) => {
    const [a, b] = [keys.indexOf(anchor.current ?? to), keys.indexOf(to)].sort((x, y) => x - y);
    setChosen(new Set(keys.slice(Math.max(0, a), b + 1)));
  };
  const only = (key: string) => {
    anchor.current = cursor.current = key;
    setChosen(new Set([key]));
  };

  const pick = (key: string, e: MouseEvent) => {
    table.current?.focus({ preventScroll: true });
    cursor.current = key;
    if (e.shiftKey) return range(key);
    if (!e.ctrlKey) return only(key);
    anchor.current = key;
    setChosen((old) => {
      const next = new Set(old);
      if (!next.delete(key)) next.add(key);
      return next;
    });
  };

  const onKeyDown = (e: KeyboardEvent) => {
    const now = cursor.current === undefined ? -1 : keys.indexOf(cursor.current);
    const moves: Record<string, number> = { ArrowDown: now + 1, ArrowUp: now - 1, Home: 0, End: keys.length - 1 };
    if (e.key in moves && keys.length) {
      const to = keys[Math.min(keys.length - 1, Math.max(0, moves[e.key]))];
      cursor.current = to;
      if (e.shiftKey) range(to);
      else only(to);
      rowAt(to)?.scrollIntoView?.({ block: "nearest" });
    } else if (e.ctrlKey && e.key.toLowerCase() === "a") setChosen(new Set(keys));
    else if (e.key === "Enter" && inOrder.length) open?.(inOrder);
    else if ((e.key === "ContextMenu" || (e.shiftKey && e.key === "F10")) && inOrder.length) {
      const box = (rowAt(cursor.current ?? inOrder[0]) ?? table.current!).getBoundingClientRect();
      setAt({ x: box.left + 24, y: box.bottom });
    } else return;
    e.preventDefault();
    e.stopPropagation();
  };

  return {
    chosen: inOrder,
    selectAll: () => setChosen(new Set(keys)),
    clear: () => {
      cursor.current = anchor.current = undefined;
      setChosen(new Set());
    },
    table: { ref: table, tabIndex: 0, "aria-label": label, onKeyDown },
    row: (key: string) => ({
      "aria-selected": chosen.has(key),
      onClick: (e: MouseEvent) => pick(key, e),
      onContextMenu: (e: MouseEvent) => {
        e.preventDefault();
        table.current?.focus({ preventScroll: true });
        // Bấm phải vào dòng ngoài nhóm đang chọn thì chỉ còn dòng đó.
        if (!chosen.has(key)) only(key);
        setAt({ x: e.clientX, y: e.clientY });
      },
    }),
    menu: at && inOrder.length ? <Menu at={at} label={label} entries={entries(inOrder)} onClose={() => setAt(undefined)} /> : null,
  };
}
