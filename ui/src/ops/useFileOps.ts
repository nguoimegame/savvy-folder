import { useState } from "react";
import type { DropEffect, DropTarget, Ipc, OpSummary, SfeError } from "../ipc";
import { useLatest } from "../lib/hooks";

interface FileOpsContext {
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
  /** File nén cần mật khẩu: hỏi, rồi chạy `retry`. */
  onPassword(retry: () => void): void;
  /** Clipboard có thể vừa đổi. */
  clipboardChanged(): void;
}

export interface FileOps {
  remove(ids?: number[]): void;
  /** Xóa một ô của Bản đồ, từ menu. */
  removeTile(tile: { session: number; id: number }): void;
  copy(cut: boolean, chosen?: number[]): void;
  /** Chép hay cắt một ô của Bản đồ, từ menu. */
  copyTile(tile: { session: number; id: number }, cut: boolean): void;
  /** `into`: dán vào thư mục đang chọn thay vì thư mục đang mở. */
  paste(into?: number): void;
  create(folder: boolean): void;
  createFrom(ext: string, label: string): void;
  createShortcut(): void;
  rename(id: number, name: string): void;
  renameList(session: number, ids: number[], names: string[]): void;
  cleanup(session: number, names: string[]): void;
  applyRules(session: number, names: string[]): void;
  roundup(session: number, names: string[]): void;
  moveTo(session: number, ids: number[], dest: string): void;
  undo(): void;
  compress(ids: number[]): void;
  extract(ids: number[]): void;
  redo(): void;
  /** Xóa vĩnh viễn các mục; chỉ gọi sau khi người dùng đã xác nhận. */
  destroy(session: number, ids: number[]): void;
  drop(paths: string[], target: DropTarget, effect?: DropEffect): void;
  status?: OpSummary;
  /** Còn lệnh đang chạy. */
  busy: boolean;
  can: { edit: boolean; rename: boolean; paste: boolean; create: boolean };
}

export function useFileOps(context: FileOpsContext): FileOps {
  const [status, setStatus] = useState<OpSummary>();
  const [running, setRunning] = useState(0);
  // Lệnh chạy lâu; lúc xong phải dùng trạng thái mới nhất của màn hình.
  const latest = useLatest(context);
  const { ipc, session, ids, searching, onMap, space } = context;
  const can = {
    edit: onMap ? !!space : session !== undefined && ids.length > 0,
    // Đổi tên nhiều mục chỉ làm được trong một thư mục.
    rename: onMap ? !!space : session !== undefined && (ids.length === 1 || (!searching && ids.length > 1)),
    paste: onMap || (session !== undefined),
    create: !onMap && !searching && session !== undefined,
  };

  const run = (call: () => Promise<OpSummary>, edit = false) => {
    const { path } = latest.current;
    latest.current.onError("");
    setStatus(undefined);
    setRunning((n) => n + 1);
    call().then(
      (summary) => {
        setRunning((n) => n - 1);
        setStatus(summary);
        latest.current.clipboardChanged();
        latest.current.changed(summary, path, edit);
      },
      (e: SfeError) => {
        setRunning((n) => n - 1);
        if (e.code === "password") return latest.current.onPassword(() => run(call, edit));
        latest.current.onError(e.message);
        latest.current.changed(undefined, path, false);
      },
    );
  };
  const failed = (e: SfeError) => latest.current.onError(e.message);

  return {
    status,
    busy: running > 0,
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
    copy(cut, chosen = ids) {
      if (!can.edit) return;
      latest.current.onError("");
      const write = () => {
        const written = onMap ? ipc.spaceClipboard(space!.session, space!.id, cut) : ipc.fileClipboard(session!, chosen, cut);
        void written.then(
          () => latest.current.clipboardChanged(),
          (e: SfeError) => (e.code === "password" ? latest.current.onPassword(write) : failed(e)),
        );
      };
      write();
    },
    copyTile(tile, cut) {
      latest.current.onError("");
      void ipc.spaceClipboard(tile.session, tile.id, cut).catch(failed);
    },
    paste(into) {
      const { session, path, onMap, searching, space } = latest.current;
      if (onMap) {
        // Ô thư mục đang chọn nhận; không thì thư mục đang xem.
        run(async () => {
          const tile = space ? await ipc.spaceRow(space.session, space.id) : undefined;
          return ipc.filePasteAt(tile?.kind === "folder" ? await ipc.spacePath(space!.session, space!.id) : path);
        });
      } else if (session === undefined) return;
      else if (into !== undefined) run(() => ipc.filePasteInto(session, into));
      else if (searching) run(() => ipc.filePasteAt(path));
      else run(() => ipc.filePaste(session));
    },
    create(folder) {
      if (can.create) run(() => ipc.fileNew(session!, folder), true);
    },
    createFrom(ext, label) {
      if (can.create) run(() => ipc.fileNewFrom(session!, ext, label), true);
    },
    createShortcut() {
      if (can.create) void ipc.newShortcut(session!).catch(failed);
    },
    rename(id, name) {
      const { session, ids, space, onMap, searching } = latest.current;
      if (onMap) {
        if (space) run(() => ipc.spaceRename(space.session, space.id, name));
      } else if (session === undefined) return;
      else if (!searching && ids.length > 1 && ids.includes(id)) run(() => ipc.fileRenameMany(session, ids, id, name));
      else run(() => ipc.fileRename(session, id, name));
    },
    renameList(session, ids, names) {
      run(() => ipc.fileRenameList(session, ids, names));
    },
    moveTo(session, ids, dest) {
      run(() => ipc.moveTo(session, ids, dest));
    },
    applyRules(session, names) {
      run(() => ipc.rulesApply(session, names));
    },
    roundup(session, names) {
      run(() => ipc.roundupApply(session, names));
    },
    cleanup(session, names) {
      run(() => ipc.cleanupApply(session, names));
    },
    compress(ids) {
      const { session } = latest.current;
      if (session !== undefined) run(() => ipc.zipCompress(session, ids));
    },
    extract(ids) {
      const { session } = latest.current;
      if (session !== undefined) run(() => ipc.zipExtract(session, ids));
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
    drop(paths, target, effect) {
      if (paths.length) run(() => (effect ? ipc.fileDrop(paths, target, effect) : ipc.fileDrop(paths, target)));
    },
  };
}
