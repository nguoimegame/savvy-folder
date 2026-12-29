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

/** Mở nhiều hơn thế này một lúc thường là bấm nhầm. */
const OPEN_AT_ONCE = 15;
/** Đuôi file app đọc được chữ bên trong. */
export const READABLE = "txt md csv log json html xml rtf docx xlsx pptx png jpg jpeg bmp gif tif tiff pdf".split(" ");

/** Các việc trên mục đang chọn hay thư mục đang mở. */
export function useActions(ipc: Ipc, explorer: Explorer, dialogs: Dialogs, clipboardChanged: () => void) {
  const {
    path, searching, atHome, onMap, rows, listing, selected, current, editing, setEditing, deferred, spaceRow, spaceSession,
    setProblem, failed, setMode, go, tabFor, setItemMenu, rereadTo, rereadHere, markOutdated, topOf, focusGrid,
  } = explorer;
  /** Đang xem bên trong file ZIP (thư mục tên *.zip thì phần lõi vẫn coi là thư mục thường). */
  const inZip = /\.zip(\\|$)/i.test(path);

  const newTypes = useLoaded(() => ipc.newTypes(), [ipc]).value ?? [];
  const sendTargets = useLoaded(() => ipc.sendTargets(), [ipc]).value ?? [];
  const [userCommands, setUserCommands] = useState<UserCommand[]>([]);
  useEffect(() => void ipc.userCommands().then(setUserCommands, () => {}), [ipc]);
  /** Đổi thì cột trái và Home đọc lại các mục ghim. */
  const [pins, setPins] = useState(0);
  const pinned = () => setPins((n) => n + 1);

  /** Làm gì đó với đường dẫn của một dòng thư mục. */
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
    // File ZIP mở như thư mục.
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
  /** Mục kế tiếp cần đổi tên, sau khi nhấn Tab trong ô đổi tên. */
  const tabTo = useRef<string>(undefined);
  /** Vừa thả bằng chuột phải, đang đợi người dùng chọn việc. */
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
      // Kết quả tìm kiếm và Bản đồ tự cập nhật; chỉ Danh sách phía sau là có thể cũ.
      if (searching || onMap) return markOutdated();
      if (!samePath(from, path)) return;
      const again = () => {
        const next = tabTo.current;
        tabTo.current = undefined;
        // Tab khi đổi tên: đọc lại rồi mở ô đổi tên của mục kế.
        if (next !== undefined) rereadTo([next], { edit: true });
        else if (summary?.names.length) rereadTo(summary.names, { edit });
        else rereadHere();
      };
      if (editing !== undefined) deferred.current = again;
      else again();
    },
  });
  useDrop(ipc, onMap || atHome || searching ? undefined : rows.session, ops.drop, (paths) => {
    // Chỉ thư mục mới ghim được.
    void ipc.missingDirs(paths).then(async (missing) => {
      for (const at of paths.filter((p) => !missing.includes(p))) await ipc.pin(at);
      pinned();
    }).catch(failed);
  }, (paths, target, at) => setDropped({ paths, target, at }));
  const startRename = () => {
    if (!ops.can.rename) return;
    // Bản đồ không có dòng để gõ tại chỗ, nên hỏi bằng hộp thoại.
    if (onMap) dialogs.ask("renameTile", { name: spaceRow!.name });
    else setEditing([...selected][0]);
  };
  /** Gõ xong tên mới; `name` là `null` khi bỏ, `next` là mục kế khi nhấn Tab. */
  const finishRename = (row: Row, name: string | null, next?: Row) => {
    setEditing(undefined);
    if (next) {
      // Không đổi gì thì sang ngay; có đổi thì đợi đổi xong, vì đọc lại đổi `id`.
      if (name === null) setEditing(next.id);
      else tabTo.current = next.name;
    }
    // Đổi tên xong thì chính lệnh đó đọc lại; bỏ thì làm nốt lần đọc đã hoãn.
    const waiting = deferred.current;
    deferred.current = undefined;
    if (name !== null) ops.rename(row.id, name);
    else waiting?.();
    // Để phím mũi tên chạy tiếp.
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
  /** Gợi ý tên cho các file đọc được chữ trong `ids`. */
  const askNames = (ids = [...selected]) => {
    const session = rows.session;
    if (session === undefined) return;
    // Dòng chưa tải thì chưa biết đuôi: cứ gửi, phần Rust tự lọc.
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
  const copyPaths = () => {
    if (rows.session === undefined || !selected.size) return;
    void rowPaths(ipc, rows.session, selected).then(copyPathText).catch(() => setProblem(t("Không chép được đường dẫn.")));
  };
  const contextMenu = (ids: number[], at: Point) => {
    if (rows.session === undefined) return;
    setProblem("");
    setItemMenu({ session: rows.session, ids, at });
  };
  /** Chờ một lệnh của Windows trên các mục `ids` rồi làm phần còn lại. */
  const shellCommand = (session: number, ids: number[], outcome: Promise<MenuOutcome>) => {
    setProblem("");
    outcome.then(
      // Lệnh trong menu có thể đã đổi thư mục, nên đọc lại.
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
        // Kết quả tìm kiếm tự cập nhật; chỉ Danh sách đang mở phía sau là có thể cũ.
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
  /** Enter trên nhiều mục: file mở bằng chương trình của nó, thư mục mở ở tab mới. */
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
  // Terminal mở ở thư mục đang xem, kể cả lúc đang tìm.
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
  /** Việc của Rust báo kết quả ở dòng trạng thái. */
  const report = (work: Promise<string>) => {
    setProblem("");
    work.then(setProblem, failed);
  };

  /** Số đợt "Dán vào hàng đợi" chưa xong. */
  const [queued, setQueued] = useState(0);
  const queuePaste = () => {
    if (atHome || searching || listing.session === undefined) return;
    setQueued((n) => n + 1);
    report(ipc.queuePaste(listing.session).finally(() => setQueued((n) => n - 1)));
  };

  return {
    ops, inZip, newTypes, sendTargets, userCommands, setUserCommands, pins, pinned, dropped, setDropped, queued,
    canRenameMany, canTerminal, open, openFile, openSelected, withFolder, startRename, finishRename, askRenameMany, askDestroy, askConvert, askNames,
    copyPaths, contextMenu, shellCommand, dragOut, terminal, runUserCommand, queuePaste, report,
  };
}
