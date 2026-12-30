import { useEffect, useRef, useState } from "react";
import { t } from "../i18n";
import type { DropTarget, Ipc, MenuOutcome, Row, SfeError, UserCommand } from "../ipc";
import { copyPathText } from "../lib/clipboard";
import { useLoaded } from "../lib/hooks";
import { formatCount } from "../listing/format";
import type { Point } from "../menu/Menu";
import { samePath } from "../nav/path";
import { IMAGES } from "../ops/ImagesDialog";
import { useDrop } from "../ops/useDrop";
import { useFileOps } from "../ops/useFileOps";
import { rowPaths } from "./rowPaths";
import type { Dialogs } from "./useDialogs";
import type { Explorer } from "./useExplorer";

/** Opening more than this at once is usually accidental. */
const OPEN_AT_ONCE = 15;
/** File extensions whose text the app can extract. */
export const READABLE = "txt md csv log json html xml rtf docx xlsx pptx png jpg jpeg bmp gif tif tiff pdf".split(" ");

/** Actions on selected items or the current folder. */
export function useActions(ipc: Ipc, explorer: Explorer, dialogs: Dialogs, clipboardChanged: () => void) {
  const {
    path, searching, atHome, onMap, rows, listing, selected, current, editing, setEditing, deferred, spaceRow, spaceSession,
    setProblem, failed, setMode, go, tabFor, setItemMenu, rereadTo, rereadHere, markOutdated, topOf, focusGrid,
  } = explorer;
  /** Currently browsing inside a ZIP file (a folder named *.zip is still treated as a normal folder
      by the core). */
  const inZip = /\.zip(\\|$)/i.test(path);

  const newTypes = useLoaded(() => ipc.newTypes(), [ipc]).value ?? [];
  const sendTargets = useLoaded(() => ipc.sendTargets(), [ipc]).value ?? [];
  const [userCommands, setUserCommands] = useState<UserCommand[]>([]);
  useEffect(() => void ipc.userCommands().then(setUserCommands, () => {}), [ipc]);
  /** Changing this makes the sidebar and Home reload pinned items. */
  const [pins, setPins] = useState(0);
  const pinned = () => setPins((n) => n + 1);

  /** Run an action with the path of a folder row. */
  const withFolder = (row: Row, use: (full: string) => void) => {
    const session = rows.session;
    if (session === undefined || row.kind !== "folder") return;
    setProblem("");
    ipc.rowPath(session, row.id).then(use, failed);
  };
  const openFile = (session: number, id: number) =>
    void ipc.openItem(session, id).catch((e: SfeError) => (e.code === "password" ? dialogs.ask("password", { retry: () => openFile(session, id) }) : failed(e)));
  const open = (row: Row) => {
    const session = rows.session;
    if (session === undefined) return;
    setProblem("");
    // ZIP files open like folders.
    if (row.kind === "folder" || row.ext.toLowerCase() === "zip")
      ipc.rowPath(session, row.id).then((full) => {
        if (current.current !== session) return;
        if (searching) setMode("list");
        go(full);
      }, failed);
    else if (row.ext.toLowerCase() === "lnk")
      ipc.linkFolder(session, row.id).then((target) => {
        if (current.current !== session) return;
        if (target === null) return void ipc.openItem(session, row.id).catch(failed);
        if (searching) setMode("list");
        go(target);
      }, failed);
    else openFile(session, row.id);
  };
  /** Next item to rename after pressing Tab in the rename input. */
  const tabTo = useRef<string>(undefined);
  /** Right-click drop just occurred; waiting for the user to choose an action. */
  const [dropped, setDropped] = useState<{ paths: string[]; target: DropTarget; at: Point }>();
  const ops = useFileOps({
    onPassword: (retry) => dialogs.ask("password", { retry }),
    ipc,
    session: rows.session,
    ids: [...selected],
    path,
    searching,
    onMap,
    space: spaceRow && spaceSession !== undefined ? { session: spaceSession, id: spaceRow.id } : undefined,
    onError: setProblem,
    clipboardChanged,
    changed: (summary, from, edit) => {
      // Search results and Space map update themselves; only the underlying List view may be stale.
      if (searching || onMap) return markOutdated();
      if (!samePath(from, path)) return;
      const again = () => {
        const next = tabTo.current;
        tabTo.current = undefined;
        // Tab while renaming: refresh, then open the rename input for the next item.
        if (next !== undefined) rereadTo([next], { edit: true });
        else if (summary?.names.length) rereadTo(summary.names, { edit });
        else rereadHere();
      };
      if (editing !== undefined) deferred.current = again;
      else again();
    },
  });
  useDrop(ipc, onMap || atHome || searching ? undefined : rows.session, ops.drop, (paths) => {
    // Only folders can be pinned.
    void ipc.missingDirs(paths).then(async (missing) => {
      for (const at of paths.filter((p) => !missing.includes(p))) await ipc.pin(at);
      pinned();
    }).catch(failed);
  }, (paths, target, at) => setDropped({ paths, target, at }));
  const startRename = () => {
    if (!ops.can.rename) return;
    // Space map has no inline row to edit, so prompt with a dialog.
    if (onMap) dialogs.ask("renameTile", { name: spaceRow!.name });
    else setEditing([...selected][0]);
  };
  /** Finished typing a new name; `name` is `null` on cancel, `next` is the next item on Tab. */
  const finishRename = (row: Row, name: string | null, next?: Row) => {
    setEditing(undefined);
    if (next) {
      // If unchanged, advance immediately; if changed, wait for completion because refresh changes `id`.
      if (name === null) setEditing(next.id);
      else tabTo.current = next.name;
    }
    // After rename, the command itself refreshes; on cancel, flush any deferred refresh.
    const waiting = deferred.current;
    deferred.current = undefined;
    if (name !== null) ops.rename(row.id, name);
    else waiting?.();
    // Keep arrow keys working.
    focusGrid();
  };
  const canRenameMany = !searching && !onMap && !atHome && selected.size > 1 && rows.session !== undefined;
  const askRenameMany = () => {
    const session = rows.session!;
    setProblem("");
    ipc.renameItems(session, [...selected]).then((items) => current.current === session && dialogs.ask("renameMany", { session, items }), failed);
  };
  const askDestroy = () => {
    const session = rows.session;
    if (session === undefined || !selected.size) return;
    const ids = [...selected];
    const what = ids.length === 1 ? `“${rows.find(ids[0])?.name ?? t("mục đang chọn")}”` : t("{0} mục", formatCount(ids.length));
    dialogs.ask("destroy", { session, ids, what });
  };
  /** Suggest names for text-readable files in `ids`. */
  const askNames = (ids = [...selected]) => {
    const session = rows.session;
    if (session === undefined) return;
    // Unloaded rows have unknown extensions: send them anyway and let Rust filter.
    const files = ids.filter((id) => {
      const ext = rows.find(id)?.ext.toLowerCase();
      return ext === undefined || READABLE.includes(ext);
    });
    if (files.length) dialogs.ask("names", { session, ids: files });
    else setProblem(t("Chọn tài liệu, ảnh hay PDF cần đặt tên trước."));
  };
  const askConvert = () => {
    const session = rows.session;
    if (session === undefined) return;
    const ids = [...selected].filter((id) => IMAGES.includes(rows.find(id)?.ext.toLowerCase() ?? ""));
    if (ids.length) dialogs.ask("images", { session, ids });
    else setProblem(t("Chọn ảnh cần đổi trước."));
  };
  /** Item waiting for the other side of a comparison. */
  const [compareLeft, setCompareLeft] = useState<{ path: string; name: string }>();
  const markCompare = (session: number, row: Row) => void ipc.rowPath(session, row.id).then((path) => setCompareLeft({ path, name: row.name }), failed);
  /** Compare two items, or one item with the marked one. */
  const compare = (session: number, ids: number[]) => {
    setProblem("");
    rowPaths(ipc, session, ids).then((paths) => {
      const [left, right] = paths.length === 2 ? paths : [compareLeft?.path, paths[0]];
      if (left) dialogs.ask("compare", { left, right });
    }, failed);
  };
  const copyPaths = () => {
    if (rows.session === undefined || !selected.size) return;
    void rowPaths(ipc, rows.session, selected).then(copyPathText).catch(() => setProblem(t("Không chép được đường dẫn.")));
  };
  const contextMenu = (ids: number[], at: Point) => {
    if (rows.session === undefined) return;
    setProblem("");
    setItemMenu({ session: rows.session, ids, at });
  };
  /** Wait for a Windows command on items `ids`, then run the follow-up. */
  const shellCommand = (session: number, ids: number[], outcome: Promise<MenuOutcome>) => {
    setProblem("");
    outcome.then(
      // A menu command may have changed the folder, so refresh.
      async (outcome) => {
        if (current.current !== session) return;
        if (outcome === "delete") return ops.remove(ids);
        if (outcome === "rename") return setEditing(ids[0]);
        if (outcome === "paste") {
          if (searching) return setProblem(t("Hãy dán ở Danh sách."));
          const one = ids.length === 1 ? rows.find(ids[0]) : undefined;
          return ops.paste(one?.kind === "folder" ? one.id : undefined);
        }
        if (outcome !== "invoked") return;
        // Search results update themselves; only the open List view behind them may be stale.
        if (searching) return markOutdated();
        const names = await ipc.namesOf(session, ids).catch(() => []);
        if (current.current !== session) return;
        rereadTo(names, { session, top: topOf(session) });
      },
      failed,
    );
  };
  const dragOut = (ids: number[]) => {
    if (rows.session === undefined) return;
    setProblem("");
    ipc.startDrag(rows.session, ids).catch(failed);
  };
  /** Enter on multiple items: files open with their default app, folders open in new tabs. */
  const openSelected = () => {
    const session = rows.session;
    if (session === undefined) return;
    if (selected.size > OPEN_AT_ONCE) return setProblem(t("Chọn tối đa {0} mục để mở cùng lúc.", OPEN_AT_ONCE));
    setProblem("");
    for (const id of selected) {
      const row = rows.find(id);
      if (row && (row.kind === "folder" || row.ext.toLowerCase() === "zip")) ipc.rowPath(session, id).then(tabFor, failed);
      else ipc.openItem(session, id).catch(failed);
    }
  };
  // Terminal opens in the current folder, even while searching.
  const canTerminal = !atHome && !onMap && !inZip && listing.session !== undefined;
  const terminal = () => {
    setProblem("");
    ipc.openTerminal(listing.session!).catch(failed);
  };
  const runUserCommand = (name: string) => {
    if (listing.session === undefined) return;
    setProblem("");
    const ids = !searching && !onMap ? [...selected] : [];
    ipc.runUserCommand(listing.session, ids, name).catch(failed);
  };
  /** Rust task that reports its result in the status bar. */
  const report = (work: Promise<string>) => {
    setProblem("");
    work.then(setProblem, failed);
  };

  /** Number of pending "Paste to queue" batches. */
  const [queued, setQueued] = useState(0);
  const queuePaste = () => {
    if (atHome || searching || listing.session === undefined) return;
    setQueued((n) => n + 1);
    report(ipc.queuePaste(listing.session).finally(() => setQueued((n) => n - 1)));
  };

  return {
    ops, inZip, newTypes, sendTargets, userCommands, setUserCommands, pins, pinned, dropped, setDropped, queued,
    canRenameMany, canTerminal, open, openFile, openSelected, withFolder, startRename, finishRename, askRenameMany, askDestroy, askConvert, askNames,
    compareLeft, markCompare, compare, copyPaths, contextMenu, shellCommand, dragOut, terminal, runUserCommand, queuePaste, report,
  };
}
