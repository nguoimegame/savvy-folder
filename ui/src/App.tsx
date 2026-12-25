import { useEffect, useRef, useState } from "react";
import "./app.css";
import type { Ipc, Row, SfeError, SortKey, Theme, View } from "./ipc";
import { FileTable } from "./listing/FileTable";
import { useListing } from "./listing/useListing";
import { SettingsPanel } from "./settings/SettingsPanel";
import { ViewerHost } from "./viewer/ViewerHost";

export function App({ ipc, initialPath }: { ipc: Ipc; initialPath: string }) {
  const [path, setPath] = useState(initialPath);
  const [draft, setDraft] = useState(initialPath);
  const [view, setView] = useState<View>({ key: "name", desc: false, filter: "", showHidden: false });
  const [selected, setSelected] = useState(new Set<number>());
  const listing = useListing(ipc, path, view);

  // id chỉ có nghĩa trong một lần mở.
  useEffect(() => setSelected(new Set()), [listing.session]);

  const [theme, setTheme] = useState<Theme>();
  const [settingsOpen, setSettingsOpen] = useState(false);
  // Nhớ dòng đang xem để khung xem không chớp khi danh sách được sắp xếp lại.
  const picked = useRef<{ session: number; row: Row }>(undefined);
  const only = selected.size === 1 ? [...selected][0] : undefined;
  const found = only === undefined ? undefined : listing.find(only);
  if (found && listing.session !== undefined) picked.current = { session: listing.session, row: found };
  const viewed =
    picked.current?.row.id === only && picked.current?.session === listing.session && picked.current?.row.kind === "file"
      ? picked.current
      : undefined;

  const go = (next: string) => {
    setDraft(next);
    if (next === path) listing.reload();
    else setPath(next);
  };
  const open = (row: Row) => {
    if (row.kind === "folder" && listing.session !== undefined) void ipc.rowPath(listing.session, row.id).then(go);
  };
  const [problem, setProblem] = useState("");
  const contextMenu = (ids: number[]) => {
    if (listing.session === undefined) return;
    setProblem("");
    ipc.showContextMenu(listing.session, ids).then(
      // Lệnh trong menu có thể đã đổi thư mục, nên đọc lại.
      (outcome) => outcome === "invoked" && listing.reload(),
      (e: SfeError) => setProblem(e.message),
    );
  };
  const dragOut = (ids: number[]) => {
    if (listing.session === undefined) return;
    setProblem("");
    ipc.startDrag(listing.session, ids).catch((e: SfeError) => setProblem(e.message));
  };
  const sortBy = (key: SortKey) => setView((v) => ({ ...v, key, desc: v.key === key ? !v.desc : key !== "name" }));

  return (
    <div className="app">
      <form
        className="bar"
        onSubmit={(e) => {
          e.preventDefault();
          go(draft.trim());
        }}
      >
        <input aria-label="Đường dẫn" value={draft} onChange={(e) => setDraft(e.target.value)} spellCheck={false} />
        <button type="button" className="secondary" onClick={() => setSettingsOpen((v) => !v)}>
          Cài đặt
        </button>
      </form>
      <main>
        {listing.error ? (
          <div className="state">
            <p>{listing.error.message}</p>
            <button type="button" className="primary" onClick={listing.reload}>
              Thử lại
            </button>
          </div>
        ) : listing.done && listing.total === 0 ? (
          <div className="state">
            <p>Thư mục này đang trống</p>
          </div>
        ) : (
          <FileTable listing={listing} selected={selected} onSelect={setSelected} onOpen={open} onContextMenu={contextMenu} onDragOut={dragOut} sort={view} onSort={sortBy} />
        )}
        <aside aria-label="Chi tiết">
          {viewed ? (
            <ViewerHost ipc={ipc} session={viewed.session} row={viewed.row} theme={theme} />
          ) : (
            <p className="mute">{selected.size ? `Đang chọn ${selected.size} mục` : "Chọn một file để xem"}</p>
          )}
        </aside>
      </main>
      <SettingsPanel ipc={ipc} open={settingsOpen} currentFolder={path} onClose={() => setSettingsOpen(false)} onTheme={setTheme} />
      <footer>{listing.total.toLocaleString("vi-VN")} mục{listing.done ? "" : ", đang đọc..."}
        <span role="status"> {problem}</span>
      </footer>
    </div>
  );
}
