import { useRef, useState } from "react";
import type { DropTarget, Ipc, OpSummary, SfeError } from "../ipc";

export interface FileOpsContext {
  ipc: Ipc;
  /** Phiên của bảng đang hiện. */
  session?: number;
  ids: number[];
  path: string;
  searching: boolean;
  onMap: boolean;
  /** Ô đang chọn trên Bản đồ. */
  space?: { session: number; id: number };
  /** Một lệnh chạy xong (hoặc lỗi giữa chừng): đọc lại chỗ đang xem. `path` là nơi lúc ra lệnh. */
  changed(summary: OpSummary | undefined, path: string, edit: boolean): void;
  onError(message: string): void;
}

export interface FileOps {
  remove(ids?: number[]): void;
  /** Xóa một ô của Bản đồ, từ menu. */
  removeTile(tile: { session: number; id: number }): void;
  copy(cut: boolean): void;
  /** Chép hay cắt một ô của Bản đồ, từ menu. */
  copyTile(tile: { session: number; id: number }, cut: boolean): void;
  /** `into`: dán vào thư mục đang chọn thay vì thư mục đang mở. */
  paste(into?: number): void;
  create(folder: boolean): void;
  rename(id: number, name: string): void;
  undo(): void;
  redo(): void;
  /** Xóa vĩnh viễn các mục; chỉ gọi sau khi người dùng đã xác nhận. */
  destroy(session: number, ids: number[]): void;
  drop(paths: string[], target: DropTarget): void;
  status?: OpSummary;
  can: { edit: boolean; rename: boolean; paste: boolean };
}

export function useFileOps(context: FileOpsContext): FileOps {
  const [status, setStatus] = useState<OpSummary>();
  // Lệnh chạy lâu; lúc xong phải dùng trạng thái mới nhất của màn hình.
  const latest = useRef(context);
  latest.current = context;
  const { ipc, session, ids, searching, onMap, space } = context;
  const can = {
    edit: onMap ? !!space : session !== undefined && ids.length > 0,
    rename: !onMap && session !== undefined && ids.length === 1,
    paste: !onMap && !searching && session !== undefined,
  };

  const run = (call: () => Promise<OpSummary>, edit = false) => {
    const { path } = latest.current;
    latest.current.onError("");
    setStatus(undefined);
    call().then(
      (summary) => {
        setStatus(summary);
        latest.current.changed(summary, path, edit);
      },
      (e: SfeError) => {
        latest.current.onError(e.message);
        latest.current.changed(undefined, path, false);
      },
    );
  };
  const failed = (e: SfeError) => latest.current.onError(e.message);

  return {
    status,
    can,
    remove(chosen = latest.current.ids) {
      const { session, space, onMap } = latest.current;
      if (onMap) {
        if (space) run(() => ipc.spaceDelete(space.session, space.id));
      } else if (session !== undefined && chosen.length) run(() => ipc.fileDelete(session, chosen));
    },
    removeTile(tile) {
      run(() => ipc.spaceDelete(tile.session, tile.id));
    },
    copy(cut) {
      if (!can.edit) return;
      latest.current.onError("");
      if (onMap) void ipc.spaceClipboard(space!.session, space!.id, cut).catch(failed);
      else void ipc.fileClipboard(session!, ids, cut).catch(failed);
    },
    copyTile(tile, cut) {
      latest.current.onError("");
      void ipc.spaceClipboard(tile.session, tile.id, cut).catch(failed);
    },
    paste(into) {
      const { session } = latest.current;
      if (session === undefined) return;
      if (into !== undefined) run(() => ipc.filePasteInto(session, into));
      else if (can.paste) run(() => ipc.filePaste(session));
    },
    create(folder) {
      if (can.paste) run(() => ipc.fileNew(session!, folder), true);
    },
    rename(id, name) {
      if (session !== undefined) run(() => ipc.fileRename(session, id, name));
    },
    undo() {
      const { session } = latest.current;
      if (session !== undefined) run(() => ipc.fileUndo(session));
    },
    redo() {
      const { session } = latest.current;
      if (session !== undefined) run(() => ipc.fileRedo(session));
    },
    destroy(session, ids) {
      run(() => ipc.fileDestroy(session, ids));
    },
    drop(paths, target) {
      if (paths.length) run(() => ipc.fileDrop(paths, target));
    },
  };
}
