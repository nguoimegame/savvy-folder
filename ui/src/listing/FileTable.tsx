import { useVirtualizer } from "@tanstack/react-virtual";
import { useEffect, useRef, type MouseEvent, type RefObject } from "react";
import type { Row, SortKey } from "../ipc";
import { formatDate, formatSize } from "./format";
import type { ListingApi } from "./useListing";

export interface FileTableProps {
  listing: ListingApi;
  /** Khung cuộn, để App giữ được vị trí qua một lần đọc lại. */
  scroller?: RefObject<HTMLDivElement | null>;
  selected: Set<number>;
  onSelect(next: Set<number>): void;
  onOpen(row: Row): void;
  onContextMenu(ids: number[]): void;
  onDragOut(ids: number[]): void;
  sort: { key: SortKey; desc: boolean };
  onSort(key: SortKey): void;
}

export const ROW_HEIGHT = 37;

export function FileTable({ listing, scroller: given, selected, onSelect, onOpen, onContextMenu, onDragOut, sort, onSort }: FileTableProps) {
  const own = useRef<HTMLDivElement>(null);
  const scroller = given ?? own;
  const marked = useRef<number>(undefined);
  const virtual = useVirtualizer({
    count: listing.total,
    getScrollElement: () => scroller.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: 12,
  });
  const items = virtual.getVirtualItems();

  useEffect(() => {
    if (!items.length) return;
    listing.ensure(items[0].index, items[items.length - 1].index);
    // Mốc cho bài đo "hiện dòng đầu" (scripts/gate-scroll.mjs).
    if (listing.session !== marked.current && listing.row(items[0].index)) {
      marked.current = listing.session;
      requestAnimationFrame(() => performance.mark("sfe:first-row"));
    }
  });

  const click = (row: Row, e: MouseEvent) => {
    if (!e.ctrlKey && !e.metaKey) return onSelect(new Set([row.id]));
    const next = new Set(selected);
    if (!next.delete(row.id)) next.add(row.id);
    onSelect(next);
  };

  // Bấm phải vào dòng ngoài nhóm đang chọn thì chỉ còn dòng đó, như File Explorer.
  const menu = (row: Row, e: MouseEvent) => {
    e.preventDefault();
    if (selected.has(row.id)) return onContextMenu([...selected]);
    onSelect(new Set([row.id]));
    onContextMenu([row.id]);
  };

  // Kéo bắt đầu khi giữ chuột trái và di quá 5 px; ít hơn thế vẫn là một cú bấm.
  const pressed = useRef<{ id: number; x: number; y: number }>(undefined);
  const press = (row: Row, e: MouseEvent) => {
    if (e.button === 0) pressed.current = { id: row.id, x: e.clientX, y: e.clientY };
  };
  const move = (e: MouseEvent) => {
    const from = pressed.current;
    if (!from) return;
    if (!(e.buttons & 1)) return void (pressed.current = undefined);
    if (Math.hypot(e.clientX - from.x, e.clientY - from.y) <= 5) return;
    pressed.current = undefined;
    if (selected.has(from.id)) return onDragOut([...selected]);
    onSelect(new Set([from.id]));
    onDragOut([from.id]);
  };

  const header = (key: SortKey, label: string) => (
    <div role="columnheader" aria-sort={sort.key === key ? (sort.desc ? "descending" : "ascending") : "none"}>
      <button type="button" onClick={() => onSort(key)}>
        {label} {sort.key === key ? (sort.desc ? "↓" : "↑") : ""}
      </button>
    </div>
  );

  return (
    <div className="table" role="grid" aria-label="File trong thư mục" aria-multiselectable="true" aria-rowcount={listing.total + 1}>
      <div className="cols head" role="row">
        {header("name", "Tên")}
        {header("modified", "Sửa lần cuối")}
        <div role="columnheader">Loại</div>
        {header("size", "Dung lượng")}
      </div>
      <div className="scroller" ref={scroller} onMouseMove={move} onMouseUp={() => (pressed.current = undefined)}>
        <div style={{ height: virtual.getTotalSize(), position: "relative" }}>
          {items.map((item) => {
            const row = listing.row(item.index);
            const style = { transform: `translateY(${item.start}px)`, height: ROW_HEIGHT };
            if (!row) return <div key={item.key} className="cols row placeholder" style={style} aria-hidden="true" />;
            return (
              <div
                key={item.key}
                role="row"
                aria-rowindex={item.index + 2}
                aria-selected={selected.has(row.id)}
                className="cols row"
                style={style}
                onMouseDown={(e) => press(row, e)}
                onClick={(e) => click(row, e)}
                onDoubleClick={() => onOpen(row)}
                onContextMenu={(e) => menu(row, e)}
              >
                <div role="gridcell" className={row.kind === "folder" ? "name folder" : "name"}>
                  {row.name}
                </div>
                <div role="gridcell" className="mute">{formatDate(row.modifiedMs)}</div>
                <div role="gridcell" className="mute">{row.kind === "folder" ? "Thư mục" : row.ext.toUpperCase()}</div>
                <div role="gridcell" className="num">{formatSize(row.size)}</div>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
