import { type Ref, useEffect, useImperativeHandle, useRef, useState } from "react";
import { t, tm } from "../i18n";
import type { Ipc, SfeError, SortKey, View } from "../ipc";
import { crumbs, parentOf } from "../nav/path";
import { goBack, goForward, push, startAt } from "../nav/useHistory";
import { useFileOps } from "../ops/useFileOps";
import { FileTable } from "./FileTable";
import { useListing } from "./useListing";

export interface SideHandle {
  session?: number;
  path: string;
  /** Handle a key while this pane is active; returns `true` if handled. */
  key(e: KeyboardEvent): boolean;
}

interface Props {
  ipc: Ipc;
  start: string;
  active: boolean;
  showHidden: boolean;
  showSystem: boolean;
  hideExt: boolean;
  folderSizes?: boolean;
  handle: Ref<SideHandle>;
  /** Copy or move items from this pane to the primary pane. */
  onSend(session: number, ids: number[], move: boolean): void;
  onError(message: string): void;
  onStatus(message: string): void;
  onPassword(retry: () => void): void;
}

/** Second pane: a compact listing for working between two folders. */
export function SidePane({ ipc, start, active, showHidden, showSystem, hideExt, folderSizes, handle, onSend, onError, onStatus, onPassword }: Props) {
  const [history, setHistory] = useState(() => startAt(start));
  const path = history.now.path;
  const [sort, setSort] = useState<{ key: SortKey; desc: boolean }>({ key: "name", desc: false });
  const view: View = { ...sort, filter: "", showHidden, showSystem };
  const listing = useListing(ipc, path, view, 1);
  const [selected, setSelected] = useState(new Set<number>());
  const [editing, setEditing] = useState<number>();
  const scroller = useRef<HTMLDivElement>(null);
  useEffect(() => {
    setSelected(new Set());
    setEditing(undefined);
  }, [listing.session]);
  const ops = useFileOps({
    ipc,
    session: listing.session,
    ids: [...selected],
    path,
    searching: false,
    onMap: false,
    changed: () => {},
    onError,
    onPassword,
    clipboardChanged: () => {},
  });
  useEffect(() => {
    if (ops.status?.message) onStatus(ops.status.message);
  }, [ops.status]);

  const failed = (e: SfeError) => onError(e.message);
  const go = (next: string) => setHistory((h) => push(h, next));
  const up = () => {
    const parent = parentOf(path);
    if (parent) go(parent);
  };
  const send = (move: boolean) => {
    if (listing.session !== undefined && selected.size) onSend(listing.session, [...selected], move);
  };

  useImperativeHandle(handle, () => ({
    session: listing.session,
    path,
    key(e) {
      const key = e.key.toLowerCase();
      const act = (run: () => void) => (e.repeat || run(), true);
      if (e.altKey) {
        if (key === "arrowleft") return act(() => setHistory(goBack));
        if (key === "arrowright") return act(() => setHistory(goForward));
        if (key === "arrowup") return act(up);
        return false;
      }
      if (e.ctrlKey) {
        if (e.shiftKey) return key === "n" && act(() => ops.create(true));
        if (key === "c") return act(() => ops.copy(false));
        if (key === "x") return act(() => ops.copy(true));
        if (key === "v") return act(() => ops.paste());
        return false;
      }
      if (key === "f6") return act(() => send(e.shiftKey));
      if (e.shiftKey) return false;
      if (key === "backspace") return act(up);
      if (key === "delete") return act(() => ops.remove());
      if (key === "f2") return act(() => ops.can.rename && setEditing([...selected][0]));
      if (key === "f5") return act(listing.reload);
      return false;
    },
  }));

  const open = (id: number, folder: boolean, ext: string) => {
    const session = listing.session;
    if (session === undefined) return;
    if (folder || ext.toLowerCase() === "zip") ipc.rowPath(session, id).then(go, failed);
    else ipc.openItem(session, id).catch(failed);
  };

  return (
    <section className={active ? "side-pane active" : "side-pane"} role="region" aria-label={t("Khung thứ hai")} data-drop-session={listing.session}>
      <header>
        <button type="button" title={t("Quay lại")} disabled={!history.back.length} onClick={() => setHistory(goBack)}>
          ←
        </button>
        <button type="button" title={t("Lên thư mục cha")} disabled={!parentOf(path)} onClick={up}>
          ↑
        </button>
        {/* For long paths, keep the trailing end where the user currently is. */}
        <nav aria-label={t("Đường dẫn khung thứ hai")} ref={(el) => void (el && (el.scrollLeft = el.scrollWidth))}>
          {crumbs(path).map((part) => (
            <button key={part.path} type="button" onClick={() => go(part.path)}>
              {part.label}
            </button>
          ))}
        </nav>
        <button type="button" disabled={!selected.size} title={t("Chép sang khung trái (F6)")} onClick={() => send(false)}>
          {t("◀ Chép")}
        </button>
        <button type="button" disabled={!selected.size} title={t("Chuyển sang khung trái (Shift F6)")} onClick={() => send(true)}>
          {t("◀ Chuyển")}
        </button>
      </header>
      {listing.error ? (
        <div className="state">
          <p>{tm(listing.error.message)}</p>
        </div>
      ) : (
        <FileTable
          listing={listing}
          scroller={scroller}
          inactive={!active}
          selected={selected}
          onSelect={setSelected}
          onOpen={(row) => open(row.id, row.kind === "folder", row.ext)}
          onContextMenu={(ids) => {
            if (listing.session === undefined) return;
            ipc.showContextMenu(listing.session, ids).then((outcome) => {
              if (outcome === "delete") ops.remove(ids);
              else if (outcome === "rename") setEditing(ids[0]);
              else if (outcome === "paste") ops.paste();
            }, failed);
          }}
          onDragOut={(ids) => listing.session !== undefined && void ipc.startDrag(listing.session, ids).catch(failed)}
          sort={view}
          onSort={(key) => setSort((s) => ({ key, desc: s.key === key ? !s.desc : key !== "name" }))}
          editing={editing}
          onEdit={(row, name) => {
            setEditing(undefined);
            if (name !== null) ops.rename(row.id, name);
            scroller.current?.closest<HTMLElement>("[role=grid]")?.focus();
          }}
          hideExt={hideExt}
          folderSizes={folderSizes}
          ipc={ipc}
        />
      )}
    </section>
  );
}
