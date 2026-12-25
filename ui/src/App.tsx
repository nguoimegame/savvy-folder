import { useEffect, useRef, useState } from "react";
import "./app.css";
import { Details } from "./details/Details";
import type { Ipc, Row, SfeError, SortKey, SpaceRow, Theme, View } from "./ipc";
import { FileTable } from "./listing/FileTable";
import { useListing } from "./listing/useListing";
import { crumbs, parentOf, samePath } from "./nav/path";
import { Sidebar } from "./nav/Sidebar";
import { type Mode, TopBar } from "./nav/TopBar";
import { useHistory } from "./nav/useHistory";
import { SettingsPanel } from "./settings/SettingsPanel";
import { SpaceMap } from "./space/SpaceMap";

/** Việc cần làm lại khi thư mục `path` đọc xong ở một lần mở mới. */
interface Restore {
  path: string;
  session?: number;
  names: string[];
  /** Vị trí cuộn cần giữ; không có thì cuộn tới mục được chọn. */
  top?: number;
}

export function App({ ipc, initialPath }: { ipc: Ipc; initialPath: string }) {
  const history = useHistory(initialPath);
  const { path } = history;
  const [view, setView] = useState<View>({ key: "name", desc: false, filter: "", showHidden: false });
  const [selected, setSelected] = useState(new Set<number>());
  const [reveal, setReveal] = useState<{ at: number; version: number }>();
  const listing = useListing(ipc, path, view);

  // id chỉ có nghĩa trong một lần mở.
  useEffect(() => {
    setSelected(new Set());
    setReveal(undefined);
  }, [listing.session]);

  const [theme, setTheme] = useState<Theme>();
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [editRequest, setEditRequest] = useState(0);
  const [filterRequest, setFilterRequest] = useState(0);
  // Nhớ dòng đang xem để khung xem không chớp khi danh sách được sắp xếp lại.
  const picked = useRef<{ session: number; row: Row }>(undefined);
  const only = selected.size === 1 ? [...selected][0] : undefined;
  const found = only === undefined ? undefined : listing.find(only);
  if (found && listing.session !== undefined) picked.current = { session: listing.session, row: found };
  const viewed = picked.current?.row.id === only && picked.current?.session === listing.session ? picked.current : undefined;

  const [problem, setProblem] = useState("");

  // Chỉ Bản đồ mới quét, nên app luôn mở ở Danh sách và không nhớ kiểu xem.
  const [mode, setMode] = useState<Mode>("list");
  // Mỗi kiểu xem một bộ lọc: cú pháp của Bản đồ không phải lọc theo tên.
  const [mapFilter, setMapFilter] = useState("");
  const [spaceRow, setSpaceRow] = useState<SpaceRow>();
  const [mapReload, setMapReload] = useState(0);
  const [mapFocus, setMapFocus] = useState(0);
  const current = useRef(listing.session);
  current.current = listing.session;
  const scroller = useRef<HTMLDivElement>(null);
  const restore = useRef<Restore>(undefined);
  /** Lần mở và vị trí cuộn của Danh sách lúc sang Bản đồ. */
  const left = useRef<{ session?: number; top: number }>({ top: 0 });

  /** Rời thư mục đang xem: ô lọc chỉ có nghĩa cho thư mục đó. */
  const leave = () => {
    setProblem("");
    setView((v) => (v.filter ? { ...v, filter: "" } : v));
    setMapFilter("");
    setSpaceRow(undefined);
  };
  /** Đọc lại thư mục đang xem mà vẫn giữ mục đang chọn và vị trí cuộn `top`. */
  const reread = (top: number) => {
    const session = listing.session;
    const again = () => listing.reload();
    if (session === undefined) return again();
    const kept = (names: string[]) => {
      if (current.current !== session) return;
      restore.current = { path, session, top, names };
      again();
    };
    if (!selected.size) return kept([]);
    void ipc.namesOf(session, [...selected]).then(kept, () => kept([]));
  };
  const reload = () => {
    setProblem("");
    if (mode === "map") return setMapReload((n) => n + 1);
    reread(scroller.current?.scrollTop ?? 0);
  };
  const go = (next: string) => {
    if (samePath(next, path)) return reload();
    leave();
    history.push(next);
  };
  const up = () => {
    const parent = parentOf(path);
    if (!parent) return;
    if (mode === "list") restore.current = { path: parent, names: [crumbs(path).at(-1)!.label] };
    leave();
    history.push(parent);
  };
  const back = () => {
    if (!history.canBack) return;
    leave();
    history.back();
  };
  const forward = () => {
    if (!history.canForward) return;
    leave();
    history.forward();
  };

  const show = (next: Mode) => {
    if (next === "map") setMapFocus((n) => n + 1);
    if (next === mode) return;
    setMode(next);
    setProblem("");
    setSpaceRow(undefined);
    const session = listing.session;
    // Bảng bị gỡ khi sang Bản đồ, nên phải nhớ vị trí cuộn từ trước.
    if (next === "map") return void (left.current = { session, top: scroller.current?.scrollTop ?? 0 });
    // Menu của Windows trên Bản đồ có thể đã xóa, đổi tên file, nên về là đọc lại.
    const pending = restore.current;
    if (pending?.path === path) {
      // Lần đọc lại trước chưa kịp trả chỗ cũ: để lần này trả.
      pending.session = session;
      listing.reload();
    } else if (session === left.current.session) reread(left.current.top);
    else listing.reload();
  };

  // Đọc lại sau một lệnh trong menu không được làm người dùng mất chỗ đang đứng.
  useEffect(() => {
    const kept = restore.current;
    const session = listing.session;
    // Ở Bản đồ không có bảng để trả vị trí cuộn; `show` lo việc đó lúc về.
    if (mode !== "list" || !kept || !listing.done || session === undefined || session === kept.session) return;
    restore.current = undefined;
    if (kept.path !== path) return;
    if (scroller.current && kept.top !== undefined) scroller.current.scrollTop = kept.top;
    if (!kept.names.length) return;
    // id đổi sau khi đọc lại, nên chọn lại theo tên.
    const { version } = listing;
    // Mục đang bị ẩn hay bị lọc mất (ví dụ lên cha từ thư mục ẩn) thì không được chọn.
    void ipc.findIds(session, kept.names).then(async (found) => {
      const ids = await ipc.visibleIds(session, found);
      if (current.current !== session) return;
      setSelected(new Set(ids));
      if (kept.top !== undefined || !ids.length) return;
      const order = await listing.idsIn(0, Math.max(0, listing.total - 1));
      const at = order.indexOf(ids[0]);
      if (current.current === session && at >= 0) setReveal({ at, version });
    });
  }, [listing.done, listing.session]);

  // Bộ lọc hay chế độ ẩn file che mất mục nào thì bỏ chọn mục đó.
  useEffect(() => {
    const session = listing.session;
    if (session === undefined || !selected.size) return;
    const asked = [...selected];
    let stale = false;
    void ipc.visibleIds(session, asked).then((ids) => {
      if (stale || current.current !== session || ids.length === asked.length) return;
      const shown = new Set(ids);
      const hidden = new Set(asked.filter((id) => !shown.has(id)));
      setSelected((now) => new Set([...now].filter((id) => !hidden.has(id))));
    });
    return () => void (stale = true);
  }, [listing.version]);

  const open = (row: Row) => {
    if (listing.session === undefined) return;
    setProblem("");
    const failed = (e: SfeError) => setProblem(e.message);
    if (row.kind === "folder") ipc.rowPath(listing.session, row.id).then(go, failed);
    else ipc.openItem(listing.session, row.id).catch(failed);
  };
  const contextMenu = (ids: number[]) => {
    const session = listing.session;
    if (session === undefined) return;
    setProblem("");
    const top = () => scroller.current?.scrollTop ?? 0;
    ipc.showContextMenu(session, ids).then(
      // Lệnh trong menu có thể đã đổi thư mục, nên đọc lại.
      async (outcome) => {
        if (outcome !== "invoked" || current.current !== session) return;
        const names = await ipc.namesOf(session, ids).catch(() => []);
        if (current.current !== session) return;
        restore.current = { path, session, top: top(), names };
        listing.reload();
      },
      (e: SfeError) => setProblem(e.message),
    );
  };
  const dragOut = (ids: number[]) => {
    if (listing.session === undefined) return;
    setProblem("");
    ipc.startDrag(listing.session, ids).catch((e: SfeError) => setProblem(e.message));
  };
  const sortBy = (key: SortKey) => setView((v) => ({ ...v, key, desc: v.key === key ? !v.desc : key !== "name" }));

  // Phím tắt chung. Chặn cả phím của WebView2: F5 tải lại trang, Ctrl F mở ô tìm của trình duyệt.
  const shortcut = (e: KeyboardEvent) => {
    const key = e.key.toLowerCase();
    const typing = !!(e.target as HTMLElement).closest?.("input, textarea, select, [role=dialog]");
    // Windows gửi AltGr thành Ctrl+Alt; đó là gõ ký tự, không phải phím tắt.
    const ctrl = e.ctrlKey && !e.altKey;
    const alt = e.altKey && !e.ctrlKey;
    // Đang mở Cài đặt thì vẫn chặn phím của WebView2 nhưng không làm gì phía sau.
    const run = (action: () => void) => {
      e.preventDefault();
      if (!settingsOpen) action();
    };
    if (key === "f5" || (ctrl && key === "r")) run(reload);
    else if ((ctrl && (key === "f" || key === "e")) || key === "f3") run(() => setFilterRequest((n) => n + 1));
    else if ((ctrl && key === "l") || (alt && key === "d")) run(() => setEditRequest((n) => n + 1));
    else if (alt && key === "arrowleft") run(back);
    else if (alt && key === "arrowright") run(forward);
    else if (alt && key === "arrowup") run(up);
    else if (key === "escape" && settingsOpen) {
      e.preventDefault();
      setSettingsOpen(false);
    } else if (key === "backspace" && !typing && !settingsOpen) run(up);
  };
  const latest = useRef(shortcut);
  latest.current = shortcut;
  useEffect(() => {
    const listen = (e: KeyboardEvent) => latest.current(e);
    // Bắt trước danh sách, để Esc đóng Cài đặt chứ không bỏ chọn.
    window.addEventListener("keydown", listen, true);
    return () => window.removeEventListener("keydown", listen, true);
  }, []);

  const empty = listing.done && listing.total === 0;
  return (
    <div
      className="app"
      // Menu mặc định của WebView2 có "Tải lại", không dùng được ở đây.
      onContextMenu={(e) => !(e.target as HTMLElement).closest("input, textarea") && e.preventDefault()}
    >
      <TopBar
        path={path}
        canBack={history.canBack}
        canForward={history.canForward}
        filter={mode === "map" ? mapFilter : view.filter}
        showHidden={view.showHidden}
        mode={mode}
        editRequest={editRequest}
        filterRequest={filterRequest}
        onBack={back}
        onForward={forward}
        onUp={up}
        onGo={go}
        onFilter={(filter) => (mode === "map" ? setMapFilter(filter) : setView((v) => ({ ...v, filter })))}
        onToggleHidden={() => setView((v) => ({ ...v, showHidden: !v.showHidden }))}
        onReload={reload}
        onSettings={() => setSettingsOpen((v) => !v)}
        onMode={show}
      />
      <main>
        <Sidebar ipc={ipc} path={path} onGo={go} />
        {mode === "map" ? (
          // Cả hai đều nghe phím trên `window`, nên không bao giờ gắn cùng lúc.
          <SpaceMap ipc={ipc} path={path} filter={mapFilter} theme={theme} reload={mapReload} focus={mapFocus} onGo={go} onSelect={setSpaceRow} onProblem={setProblem} />
        ) : listing.error ? (
          <div className="state">
            <p>{listing.error.message}</p>
            <button type="button" className="primary" onClick={listing.reload}>
              Thử lại
            </button>
          </div>
        ) : empty ? (
          <div className="state">
            <p>{view.filter ? `Không có mục nào khớp “${view.filter}”` : "Thư mục này đang trống"}</p>
          </div>
        ) : (
          <FileTable listing={listing} scroller={scroller} selected={selected} onSelect={setSelected} onOpen={open} onContextMenu={contextMenu} onDragOut={dragOut} sort={view} onSort={sortBy} reveal={reveal} />
        )}
        <Details ipc={ipc} theme={theme} one={viewed} count={selected.size} space={spaceRow} map={mode === "map"} />
      </main>
      <SettingsPanel ipc={ipc} open={settingsOpen} currentFolder={path} onClose={() => setSettingsOpen(false)} onTheme={setTheme} />
      <footer>
        {/* Bản đồ có dòng trạng thái riêng. */}
        {mode === "list" && (
          <>
            {listing.total.toLocaleString("vi-VN")} mục{listing.done || listing.error ? "" : ", đang đọc..."}
            {selected.size > 0 && <span> · đã chọn {selected.size.toLocaleString("vi-VN")}</span>}
          </>
        )}
        <span role="status"> {problem}</span>
      </footer>
    </div>
  );
}
