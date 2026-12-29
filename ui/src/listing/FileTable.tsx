import { FolderSize } from "./folderSizes";
import { useVirtualizer } from "@tanstack/react-virtual";
import { useEffect, useRef, useState, type CSSProperties, type MouseEvent, type RefObject } from "react";
import { msg, rtl, t } from "../i18n";
import { Icon } from "../Icon";
import type { Group, Ipc, Row, SortKey } from "../ipc";
import { useLatest, useWindowEvent } from "../lib/hooks";
import { flipped } from "../lib/sets";
import { formatDate, formatSize } from "./format";
import { iconOf, typeName } from "./kinds";
import { RenameBox } from "../ops/RenameBox";
import { drawsContent, hasColumns, type Layout, LAYOUTS } from "./layouts";
import { Detail, Thumb } from "./thumbs";
import { type Column, COLUMNS, type ColumnId, DEFAULT_COLUMNS, MIN_WIDTH, moveColumn } from "./columns";
import { lines as toLines } from "./lines";
import { type Entry, Menu, type Point } from "../menu/Menu";
import type { ListingApi } from "./useListing";

interface FileTableProps {
  listing: ListingApi;
  /** Khung cuộn, để App giữ được vị trí qua một lần đọc lại. */
  scroller?: RefObject<HTMLDivElement | null>;
  selected: Set<number>;
  onSelect(next: Set<number>): void;
  onOpen(row: Row): void;
  /** Enter khi đang chọn nhiều mục. */
  onOpenMany?(): void;
  /** Bấm nút giữa vào một dòng. */
  onMiddle?(row: Row): void;
  onContextMenu(ids: number[], at: { x: number; y: number }): void;
  onDragOut(ids: number[]): void;
  sort: { key: SortKey; desc: boolean };
  onSort(key: SortKey): void;
  /** Vị trí cần đưa con trỏ tới trong thứ tự `version`, ví dụ thư mục vừa rời khi đi lên cha. */
  reveal?: { at: number; version: number };
  /** Kết quả tìm kiếm: thêm cột Thư mục. */
  showFolder?: boolean;
  hideExt?: boolean;
  layout?: Layout;
  /** Có thì vẽ icon thật và ảnh thu nhỏ. */
  ipc?: Ipc;
  columnSet?: Column[];
  onColumns?(next: Column[]): void;
  group?: SortKey;
  /** Hiện ô đánh dấu trên từng mục. */
  checkboxes?: boolean;
  /** Mở thư mục chứa một dòng. */
  folderSizes?: boolean;
  /** Nhãn màu của một dòng. */
  labelOf?(row: Row): string | undefined;
  /** Trạng thái Git của một dòng. */
  gitOf?(row: Row): string | undefined;
  /** Khung khác đang được dùng: không nghe phím. */
  inactive?: boolean;
  /** Space khi đang chọn một mục. */
  onPeek?(): void;
  onReveal?(row: Row): void;
  /** `id` của dòng đang đổi tên. */
  editing?: number;
  /** Xong đổi tên; `null` là bỏ. */
  onEdit?(row: Row, name: string | null, next?: Row): void;
  /** Các mục đã Cắt, vẽ mờ. */
  cut?: ReadonlySet<number>;
  /** Bấm phải vào vùng trống. */
  onBlankMenu?(at: { x: number; y: number }): void;
}

const HEADER_HEIGHT = 34;

/** Chữ của tiêu đề nhóm; nhóm theo loại chỉ có đuôi file. */
const groupTitle = ({ label, count }: Group, by?: SortKey) =>
  `${by === "name" ? label : by !== "type" ? t(label) : label ? typeName({ kind: "file", ext: label } as Row) : t("Thư mục và file không đuôi")} (${count})`;
const SYNC = { cloud: ["cloud", msg("Chỉ trên mây")], local: ["check", msg("Đã có trên máy")], pinned: ["pin", msg("Luôn giữ trên máy")] } as const;

/** Phím đang dành cho ô nhập, hộp thoại, khung chi tiết hoặc nút thì danh sách không nhận. */
export function taken(e: KeyboardEvent) {
  const target = e.target as HTMLElement;
  if (e.defaultPrevented || e.altKey || e.metaKey || target.closest?.(`input, textarea, select, iframe, aside[aria-label='${t("Chi tiết")}']`)) return true;
  // Hộp thoại đang mở thì con trỏ có thể vẫn nằm ngoài nó.
  if (document.querySelector("[role=dialog]:not([hidden])")) return true;
  return (e.key === "Enter" || e.key === " ") && !!target.closest?.("button, summary, a");
}

export function FileTable({ listing, scroller: given, selected, onSelect, onOpen, onMiddle, onContextMenu, onDragOut, sort, onSort, reveal, showFolder, onOpenMany,
  hideExt, inactive, onPeek, folderSizes, labelOf, gitOf, layout = "details", ipc, columnSet = DEFAULT_COLUMNS, onColumns, group, checkboxes, onReveal, editing, onEdit, cut, onBlankMenu }: FileTableProps) {
  const own = useRef<HTMLDivElement>(null);
  const scroller = given ?? own;
  const marked = useRef<number>(undefined);
  const { height, cell, icon } = LAYOUTS[layout];
  const [width, setWidth] = useState(0);
  useEffect(() => {
    const box = scroller.current;
    if (!box) return;
    const measure = () => setWidth(box.clientWidth);
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(box);
    return () => watch.disconnect();
  }, []);
  const across = cell ? Math.max(1, Math.floor(width / cell)) : 1;
  const grid = toLines(listing.total, across, group ? listing.groups : undefined);
  const virtual = useVirtualizer({
    count: grid.count,
    getScrollElement: () => scroller.current,
    estimateSize: (i) => (grid.at(i).header ? HEADER_HEIGHT : height),
    overscan: cell ? 3 : 12,
  });
  // Đổi kiểu xem thì mọi vị trí đã đo đều sai.
  useEffect(() => virtual.measure(), [height, across, grid.count, listing.version, listing.groups]);
  const shownLines = virtual.getVirtualItems().filter((line) => line.index < grid.count);
  const items = shownLines.flatMap((line) => {
    const { start, n } = grid.at(line.index);
    return Array.from({ length: n }, (_, column) => ({ index: start + column, column, start: line.start }));
  });
  const titles = shownLines.flatMap((line) => {
    const { header } = grid.at(line.index);
    return header ? [{ header, start: line.start }] : [];
  });

  useEffect(() => {
    if (!items.length) return;
    listing.ensure(items[0].index, items[items.length - 1].index);
    // Mốc cho bài đo "hiện dòng đầu" (scripts/gate-scroll.mjs).
    if (listing.session !== marked.current && listing.row(items[0].index)) {
      marked.current = listing.session;
      requestAnimationFrame(() => performance.mark("sfe:first-row"));
    }
  });

  // Con trỏ bàn phím là một vị trí; thứ tự đổi thì vị trí cũ hết nghĩa.
  const [cursor, setCursor] = useState<number>();
  const anchor = useRef<number>(undefined);
  const asked = useRef(0);
  // Kết quả tìm kiếm đổi liên tục trong lúc đọc, nên con trỏ đi theo mục nó đang chỉ.
  const pointed = useRef<number>(undefined);
  const point = (at: number) => {
    pointed.current = listing.row(at)?.id;
    setCursor(at);
  };
  useEffect(() => {
    setCursor(undefined);
    anchor.current = undefined;
    asked.current++;
  }, [listing.session, listing.version]);
  useEffect(() => void (pointed.current = undefined), [listing.session]);
  const followed = useRef(false);
  useEffect(() => {
    if (cursor !== undefined || pointed.current === undefined) return;
    const at = listing.locate?.(pointed.current);
    if (at === undefined) return;
    followed.current = true;
    anchor.current = at;
    setCursor(at);
  });
  // Bảng bị gỡ (lọc không còn gì) thì câu trả lời đang chờ cũng hết hạn.
  useEffect(() => () => void asked.current++, []);

  useEffect(() => {
    if (!reveal || reveal.version !== listing.version) return;
    point(reveal.at);
    anchor.current = reveal.at;
  }, [reveal]);

  useEffect(() => {
    // Con trỏ tự đi theo mục thì không kéo màn hình khỏi chỗ người dùng đang xem.
    if (cursor !== undefined && !followed.current) virtual.scrollToIndex(grid.lineOf(cursor));
    followed.current = false;
  }, [cursor]);

  // Ô đổi tên phải nằm trong màn hình.
  useEffect(() => {
    if (editing !== undefined && cursor !== undefined) virtual.scrollToIndex(grid.lineOf(cursor));
  }, [editing]);

  /** Chọn các vị trí giữa `from` và `to`. Câu trả lời về muộn hơn thao tác mới thì bỏ. */
  const selectRange = (from: number, to: number) => {
    const turn = ++asked.current;
    const one = from === to ? listing.row(from) : undefined;
    if (one) return onSelect(new Set([one.id]));
    void listing.idsIn(Math.min(from, to), Math.max(from, to)).then(
      (ids) => asked.current === turn && onSelect(new Set(ids)),
      () => {}, // phiên vừa đóng thì không còn gì để chọn
    );
  };

  // Danh sách có thể dịch dòng giữa hai lần bấm, nên bấm đúp chỉ mở mục đã nhận cả hai.
  const clicked = useRef<{ session?: number; id: number }>(undefined);
  const doubleClick = (row: Row) => {
    if (clicked.current?.session === listing.session && clicked.current?.id === row.id) onOpen(row);
  };
  const toggle = (id: number) => onSelect(flipped(selected, id));

  // Gõ chữ để nhảy tới tên; ngừng gõ 1 giây thì bắt đầu lại.
  const typed = useRef({ text: "", at: 0 });
  const jump = (key: string) => {
    const session = listing.session;
    if (showFolder || !ipc || session === undefined) return false;
    const now = Date.now();
    const text = now - typed.current.at < 1000 ? typed.current.text + key : key;
    if (text === " ") return false;
    typed.current = { text, at: now };
    // Gõ mãi một chữ là đi lần lượt các tên bắt đầu bằng chữ đó.
    const cycle = [...text].every((c) => c === text[0]);
    const from = cursor === undefined ? 0 : cursor + (cycle ? 1 : 0);
    const turn = ++asked.current;
    void ipc.findPrefix(session, cycle ? text[0] : text, from).then(
      (at) => {
        if (at === null || asked.current !== turn) return;
        point(at);
        anchor.current = at;
        selectRange(at, at);
      },
      () => {},
    );
    return true;
  };

  /** Khung đang kéo, theo tọa độ trong vùng cuộn. */
  const [band, setBand] = useState<{ left: number; top: number; width: number; height: number }>();
  const banded = useRef(false);
  const bandSelect = (x0: number, y0: number, x1: number, y1: number, keep: Set<number>) => {
    const turn = ++asked.current;
    const [top, bottom] = [Math.min(y0, y1), Math.max(y0, y1)];
    const cellWidth = (width - 8) / across;
    const column = (x: number) => Math.floor((x - 8) / cellWidth);
    const [first, last] = [column(Math.min(x0, x1)), column(Math.max(x0, x1))];
    const wanted: number[] = [];
    const from = virtual.getVirtualItemForOffset(top);
    for (let i = from?.index ?? grid.count, start = from?.start ?? 0; i < grid.count && start <= bottom; i++) {
      const line = grid.at(i);
      const size = line.header ? HEADER_HEIGHT : height;
      if (start + size > top)
        for (let c = 0; c < line.n; c++) if (across === 1 || (c >= first && c <= last)) wanted.push(line.start + c);
      start += size;
    }
    if (!wanted.length) return onSelect(new Set(keep));
    const low = wanted[0];
    void listing.idsIn(low, wanted[wanted.length - 1]).then(
      (ids) => asked.current === turn && onSelect(new Set([...keep, ...wanted.map((at) => ids[at - low]).filter((id) => id !== undefined)])),
      () => {},
    );
  };
  /** Bấm ở chỗ này rồi kéo là kéo khung chọn, không phải kéo file. */
  const bandable = (target: HTMLElement) => {
    const item = target.closest("[role=row]");
    if (!item) return true;
    return layout === "details" && item.getAttribute("aria-selected") !== "true" && !target.closest(".name");
  };
  const startBand = (e: MouseEvent) => {
    banded.current = false;
    const target = e.target as HTMLElement;
    if (e.button !== 0 || !bandable(target)) return;
    const box = scroller.current!;
    // Bấm vào thanh cuộn không phải bấm vào chỗ trống.
    const inside = e.clientX - box.getBoundingClientRect().left - box.clientLeft;
    if (inside < 0 || inside >= box.clientWidth) return;
    const point = (at: { clientX: number; clientY: number }) => {
      const r = box.getBoundingClientRect();
      return { x: at.clientX - r.left - box.clientLeft, y: at.clientY - r.top + box.scrollTop };
    };
    const from = point(e);
    const keep = e.ctrlKey || e.metaKey ? selected : new Set<number>();
    const blank = !target.closest("[role=row]");
    const drag = (move: globalThis.MouseEvent) => {
      const r = box.getBoundingClientRect();
      if (r.height && move.clientY > r.bottom) box.scrollTop += 24;
      if (r.height && move.clientY < r.top) box.scrollTop -= 24;
      const to = point(move);
      if (!banded.current && Math.hypot(to.x - from.x, to.y - from.y) <= 5) return;
      banded.current = true;
      setBand({ left: Math.min(from.x, to.x), top: Math.min(from.y, to.y), width: Math.abs(to.x - from.x), height: Math.abs(to.y - from.y) });
      // Cột đầu nằm ở mép phải khi giao diện viết từ phải sang trái.
      const across = (x: number) => (rtl ? box.clientWidth - x : x);
      latestBand.current(across(from.x), from.y, across(to.x), to.y, keep);
    };
    const stop = () => {
      window.removeEventListener("mousemove", drag);
      window.removeEventListener("mouseup", stop);
      setBand(undefined);
      // Bấm vào chỗ trống mà không kéo thì bỏ chọn.
      if (!banded.current && blank && !keep.size) {
        asked.current++;
        onSelect(new Set());
      }
    };
    window.addEventListener("mousemove", drag);
    window.addEventListener("mouseup", stop);
  };
  const latestBand = useLatest(bandSelect);

  const click = (row: Row, index: number, e: MouseEvent) => {
    if (banded.current) return void (banded.current = false);
    if (e.detail < 2) clicked.current = { session: listing.session, id: row.id };
    point(index);
    if (e.shiftKey && anchor.current !== undefined) return selectRange(anchor.current, index);
    anchor.current = index;
    asked.current++;
    if (!e.ctrlKey && !e.metaKey) return onSelect(new Set([row.id]));
    toggle(row.id);
  };

  const keys = (e: KeyboardEvent) => {
    if (inactive || taken(e) || !listing.total) return;
    const last = listing.total - 1;
    const page = across * Math.max(1, Math.floor((scroller.current?.clientHeight ?? 0) / height) - 1);
    const first = () => across * Math.ceil((scroller.current?.scrollTop ?? 0) / height);
    const step = (by: number) => (cursor === undefined ? first() : cursor + by);
    const to: Record<string, () => number> = {
      ArrowDown: () => (cursor === undefined ? first() : grid.move(cursor, 1)),
      ArrowUp: () => (cursor === undefined ? first() : grid.move(cursor, -1)),
      ...(across > 1 ? { ArrowRight: () => step(rtl ? -1 : 1), ArrowLeft: () => step(rtl ? 1 : -1) } : {}),
      PageDown: () => step(page),
      PageUp: () => step(-page),
      Home: () => 0,
      End: () => last,
    };
    if (to[e.key]) {
      e.preventDefault();
      const next = Math.min(last, Math.max(0, to[e.key]()));
      point(next);
      // Giữ Ctrl thì chỉ đưa con trỏ, lựa chọn giữ nguyên.
      if (e.ctrlKey && !e.shiftKey) return;
      if (!e.shiftKey || anchor.current === undefined) anchor.current = next;
      selectRange(anchor.current, next);
    } else if (e.ctrlKey && e.key === " " && cursor !== undefined) {
      e.preventDefault();
      const id = listing.row(cursor)?.id;
      anchor.current = cursor;
      if (id !== undefined) toggle(id);
    } else if (e.key === " " && !e.ctrlKey && onPeek && selected.size === 1 && Date.now() - typed.current.at >= 1000) {
      // Đang gõ dở một tên thì dấu cách là của tên đó.
      e.preventDefault();
      if (!e.repeat) onPeek();
    } else if (!e.ctrlKey && e.key.length === 1 && jump(e.key)) {
      e.preventDefault();
    } else if ((e.ctrlKey && e.key.toLowerCase() === "a")) {
      e.preventDefault();
      selectRange(0, last);
    } else if (e.key === "Escape") {
      asked.current++;
      onSelect(new Set());
    } else if (e.key === "Enter" && selected.size > 1) {
      if (!e.repeat) onOpenMany?.();
    } else if (e.key === "Enter" && selected.size === 1) {
      const [id] = selected;
      const at = cursor === undefined ? undefined : listing.row(cursor);
      const row = at?.id === id ? at : listing.find(id);
      if (row) (e.ctrlKey && onReveal ? onReveal : onOpen)(row);
    }
  };
  useWindowEvent("keydown", keys);

  // Bấm phải vào dòng ngoài nhóm đang chọn thì chỉ còn dòng đó, như File Explorer.
  const menu = (row: Row, index: number, e: MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    asked.current++;
    point(index);
    anchor.current = index;
    const at = { x: e.clientX, y: e.clientY };
    if (selected.has(row.id)) return onContextMenu([...selected], at);
    onSelect(new Set([row.id]));
    onContextMenu([row.id], at);
  };

  // Kéo bắt đầu khi giữ chuột trái hay phải và di quá 5 px; ít hơn thế vẫn là một cú bấm.
  const pressed = useRef<{ id: number; x: number; y: number; held: number }>(undefined);
  const press = (row: Row, e: MouseEvent) => {
    if (e.button === 1) e.preventDefault(); // không bật cuộn tự động
    // `buttons`: bit 1 là trái, bit 2 là phải.
    if (e.button !== 1 && !bandable(e.target as HTMLElement)) pressed.current = { id: row.id, x: e.clientX, y: e.clientY, held: e.button === 0 ? 1 : 2 };
  };
  const move = (e: MouseEvent) => {
    const from = pressed.current;
    if (!from) return;
    if (!(e.buttons & from.held)) return void (pressed.current = undefined);
    if (Math.hypot(e.clientX - from.x, e.clientY - from.y) <= 5) return;
    pressed.current = undefined;
    asked.current++;
    if (selected.has(from.id)) return onDragOut([...selected]);
    onSelect(new Set([from.id]));
    onDragOut([from.id]);
  };

  // Kết quả tìm kiếm chỉ có đúng ba cột mặc định.
  const chosen = showFolder ? DEFAULT_COLUMNS : columnSet;
  const editable = !showFolder && !!onColumns;
  const [columnMenu, setColumnMenu] = useState<Point>();
  const dragged = useRef<ColumnId>(undefined);
  const columnEntries: Entry[] = (Object.keys(COLUMNS) as ColumnId[]).map((id) => {
    const on = chosen.some((c) => c.id === id);
    return {
      label: COLUMNS[id].label,
      checked: on,
      run: () => onColumns?.(on ? chosen.filter((c) => c.id !== id) : [...chosen, { id, width: COLUMNS[id].width }]),
    };
  });
  /** Cột Tên co giãn, nên kéo cạnh trái của một cột sang trái là nới nó ra. */
  const resize = (id: ColumnId, e: MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    const from = e.clientX;
    const width = chosen.find((c) => c.id === id)!.width;
    const drag = (move: globalThis.MouseEvent) =>
      onColumns?.(chosen.map((c) => (c.id === id ? { id, width: Math.max(MIN_WIDTH, width + (from - move.clientX) * (rtl ? -1 : 1)) } : c)));
    const stop = () => {
      window.removeEventListener("mousemove", drag);
      window.removeEventListener("mouseup", stop);
    };
    window.addEventListener("mousemove", drag);
    window.addEventListener("mouseup", stop);
  };
  const header = (key: SortKey, label: string) => (
    <button type="button" onClick={() => onSort(key)}>
      {label} {sort.key === key ? (sort.desc ? "↓" : "↑") : ""}
    </button>
  );
  const sorted = (key?: SortKey) => (sort.key === key ? (sort.desc ? "descending" : "ascending") : "none");

  const shown = (row: Row) =>
    hideExt && row.kind === "file" && row.ext && row.name.length > row.ext.length + 1 ? row.name.slice(0, -row.ext.length - 1) : row.name;

  const columns = hasColumns(layout);
  const chosenWidths = (showFolder ? DEFAULT_COLUMNS : columnSet).map((c) => `minmax(0, ${c.width}px)`).join(" ");
  const template = `${showFolder ? "minmax(0, 3fr) minmax(0, 2fr)" : "minmax(180px, 1fr)"} ${chosenWidths}`;
  const cols = !columns ? "cell" : showFolder ? "cols found" : "cols";
  return (
    <div
      className="table"
      role="grid"
      aria-label={t(showFolder ? "Kết quả tìm kiếm" : "File trong thư mục")}
      aria-multiselectable="true"
      aria-rowcount={listing.total + 1}
      data-layout={layout}
      data-drop-here={showFolder ? undefined : ""}
      style={columns ? ({ "--cols": template } as CSSProperties) : undefined}
      tabIndex={0}
      aria-activedescendant={cursor === undefined ? undefined : `row-${cursor}`}
      // Phím Menu và Shift+F10 bắn sự kiện vào bảng đang có con trỏ, không vào dòng.
      onContextMenu={(e) => {
        e.preventDefault();
        const target = e.target as HTMLElement;
        // Dòng tự xử lý và chặn sự kiện, nên tới được đây từ khung cuộn là bấm vào chỗ trống.
        if (onBlankMenu && target.closest(".scroller")) return onBlankMenu({ x: e.clientX, y: e.clientY });
        if (!selected.size || target.closest(".head")) return;
        // Mở bằng phím thì menu nằm ngay dưới dòng có con trỏ; dòng đó bị cuộn khuất thì ở góc bảng.
        const row = document.getElementById(`row-${cursor}`)?.getBoundingClientRect();
        const box = scroller.current!.getBoundingClientRect();
        const seen = row && row.bottom > box.top && row.top < box.bottom;
        onContextMenu([...selected], { x: box.left + 40, y: seen ? row.bottom : box.top });
      }}
    >
      {columns && (
        <div
          className={`${cols} head`}
          role="row"
          onContextMenu={(e) => {
            if (!editable) return;
            e.preventDefault();
            e.stopPropagation();
            setColumnMenu({ x: e.clientX, y: e.clientY });
          }}
        >
          <div role="columnheader" aria-sort={sorted("name")}>
            {checkboxes && (
              <input
                type="checkbox"
                className="pick"
                aria-label={t("Chọn tất cả")}
                checked={listing.total > 0 && selected.size >= listing.total}
                onChange={(e) => (e.target.checked ? selectRange(0, listing.total - 1) : (asked.current++, onSelect(new Set())))}
              />
            )}
            {header("name", t("Tên"))}
          </div>
          {showFolder && <div role="columnheader">{t("Thư mục")}</div>}
          {chosen.map(({ id }) => {
            const { label } = COLUMNS[id];
            // Chỉ mục tìm kiếm không xếp được theo loại.
            const key = showFolder && id === "type" ? undefined : COLUMNS[id].sort;
            return (
              <div
                key={id}
                role="columnheader"
                className={`c-${id}${id === "size" ? " num" : " c-extra"}`}
                aria-sort={key ? sorted(key) : undefined}
                onMouseDown={(e) => editable && e.button === 0 && (dragged.current = id)}
                onMouseUp={() => {
                  if (dragged.current) onColumns?.(moveColumn(chosen, dragged.current, id));
                  dragged.current = undefined;
                }}
              >
                {editable && <span className="grip" aria-hidden="true" onMouseDown={(e) => resize(id, e)} />}
                {key ? header(key, label) : label}
              </div>
            );
          })}
        </div>
      )}
      {columnMenu && <Menu at={columnMenu} label={t("Cột")} entries={columnEntries} onClose={() => setColumnMenu(undefined)} />}
      <div className="scroller" ref={scroller} onMouseDown={startBand} onMouseMove={move} onMouseUp={() => (pressed.current = undefined)}>
        <div style={{ height: virtual.getTotalSize(), position: "relative" }}>
          {band && <div className="band" style={band} aria-hidden="true" />}
          {titles.map(({ header: group_, start }) => (
            <div key={`g${group_.label}`} className="group" role="presentation" style={{ transform: `translateY(${start}px)`, height: HEADER_HEIGHT }}>
              {groupTitle(group_, group)}
            </div>
          ))}
          {items.map((item) => {
            const row = listing.row(item.index);
            const style = cell
              ? { transform: `translate(${(item.column * 100)}%, ${item.start}px)`, height, width: `calc((100% - 8px) / ${across})` }
              : { transform: `translateY(${item.start}px)`, height };
            if (!row) return <div key={item.index} className={`${cols} row placeholder`} style={style} aria-hidden="true" />;
            return (
              <div
                key={item.index}
                id={`row-${item.index}`}
                role="row"
                aria-rowindex={item.index + 2}
                aria-selected={selected.has(row.id)}
                data-drop-row={row.kind === "folder" ? row.id : undefined}
                className={`${cols} row${cursor === item.index ? " cursor" : ""}${cut?.has(row.id) ? " cut" : ""}`}
                style={style}
                onMouseDown={(e) => press(row, e)}
                onClick={(e) => click(row, item.index, e)}
                onDoubleClick={() => doubleClick(row)}
                onAuxClick={(e) => e.button === 1 && onMiddle?.(row)}
                onContextMenu={(e) => menu(row, item.index, e)}
              >
                <div role="gridcell" className="name" title={row.name}>
                  {checkboxes && (
                    <input
                      type="checkbox"
                      className="pick"
                      tabIndex={-1}
                      aria-label={t("Chọn {0}", row.name)}
                      checked={selected.has(row.id)}
                      onMouseDown={(e) => e.stopPropagation()}
                      onClick={(e) => e.stopPropagation()}
                      onDoubleClick={(e) => e.stopPropagation()}
                      onChange={() => {
                        asked.current++;
                        point(item.index);
                        anchor.current = item.index;
                        toggle(row.id);
                      }}
                    />
                  )}
                  {ipc && listing.session !== undefined ? (
                    <Thumb ipc={ipc} session={listing.session} row={row} size={icon} content={drawsContent(layout)} fallback={iconOf(row)} />
                  ) : (
                    <Icon name={iconOf(row)} />
                  )}
                  {editing === row.id ? (
                    <RenameBox
                      name={row.name}
                      folder={row.kind === "folder"}
                      onDone={(name, step) => onEdit?.(row, name, step ? listing.row(item.index + step) : undefined)}
                    />
                  ) : (
                    <span>{shown(row)}</span>
                  )}
                  {gitOf?.(row) && (
                    <i className="git-mark" data-git={gitOf(row)} role="img" aria-label={`Git: ${gitOf(row)}`}>
                      {gitOf(row)![0].toUpperCase()}
                    </i>
                  )}
                  {labelOf?.(row) && <i className="label-dot" data-label={labelOf(row)} role="img" aria-label={t("Có nhãn")} />}
                  {row.sync && (
                    <span className="sync" role="img" aria-label={t(SYNC[row.sync][1])} title={t(SYNC[row.sync][1])}>
                      <Icon name={SYNC[row.sync][0]} />
                    </span>
                  )}
                </div>
                {columns ? (
                  <>
                    {showFolder && (
                      <div role="gridcell" className="mute">
                        <button
                          type="button"
                          className="folder"
                          // Từ bàn phím thì dùng Ctrl Enter.
                          tabIndex={-1}
                          title={row.folder ? t("Mở thư mục chứa (Ctrl Enter): {0}", row.folder) : t("Mở thư mục chứa (Ctrl Enter)")}
                          onClick={(e) => {
                            e.stopPropagation();
                            onReveal?.(row);
                          }}
                          onDoubleClick={(e) => e.stopPropagation()}
                        >
                          {row.folder || "."}
                        </button>
                      </div>
                    )}
                    {chosen.map(({ id }) => (
                      <div key={id} role="gridcell" className={`c-${id}${id === "size" ? " num" : " mute c-extra"}`}>
                        {id === "modified" ? (
                          formatDate(row.modifiedMs)
                        ) : id === "created" ? (
                          row.createdMs ? formatDate(row.createdMs) : ""
                        ) : id === "type" ? (
                          typeName(row)
                        ) : id === "size" ? (
                          row.kind === "folder" && folderSizes && ipc && listing.session !== undefined && !showFolder ? (
                            <FolderSize ipc={ipc} session={listing.session} row={row} />
                          ) : (
                            formatSize(row.size)
                          )
                        ) : ipc && listing.session !== undefined ? (
                          <Detail ipc={ipc} session={listing.session} row={row} field={id} />
                        ) : null}
                      </div>
                    ))}
                  </>
                ) : layout === "tiles" || layout === "content" ? (
                  <div role="gridcell" className="mute note">
                    {layout === "content" ? `${typeName(row)} · ${formatDate(row.modifiedMs)}` : typeName(row)}
                    {row.size !== null && ` · ${formatSize(row.size)}`}
                  </div>
                ) : null}
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
