import { useEffect, useState } from "react";
import "./app.css";
import type { Ipc, Row, SfeError, SortKey, View } from "./ipc";
import { FileTable } from "./listing/FileTable";
import { useListing } from "./listing/useListing";
import { ThemePicker } from "./theme/ThemePicker";

export function App({ ipc, initialPath }: { ipc: Ipc; initialPath: string }) {
  const [path, setPath] = useState(initialPath);
  const [draft, setDraft] = useState(initialPath);
  const [view, setView] = useState<View>({ key: "name", desc: false, filter: "", showHidden: false });
  const [selected, setSelected] = useState(new Set<number>());
  const listing = useListing(ipc, path, view);

  // id chỉ có nghĩa trong một lần mở.
  useEffect(() => setSelected(new Set()), [listing.session]);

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
        <ThemePicker ipc={ipc} />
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
          <p className="mute">{selected.size ? `Đang chọn ${selected.size} mục` : "Chọn một file để xem"}</p>
        </aside>
      </main>
      <footer>{listing.total.toLocaleString("vi-VN")} mục{listing.done ? "" : ", đang đọc..."}
        <span role="status"> {problem}</span>
      </footer>
    </div>
  );
}
