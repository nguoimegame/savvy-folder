import { useState } from "react";
import type { DropEffect, DropTarget, Ipc, OpSummary, SfeError } from "../ipc";
import { useLatest } from "../lib/hooks";

interface FileOpsContext {
  ipc: Ipc;
  /** Session of the visible table. */
  session?: number;
  ids: number[];
  path: string;
  searching: boolean;
  onMap: boolean;
  /** Selected tile in the space map. */
  space?: { session: number; id: number };
  /** Command finished (or failed mid-way): reload the current view. `path` is where it was issued. */
  changed(summary: OpSummary | undefined, path: string, edit: boolean): void;
  onError(message: string): void;
  /** Archive needs a password: prompt, then run `retry`. */
  onPassword(retry: () => void): void;
  /** Clipboard may have just changed. */
  clipboardChanged(): void;
}

export interface FileOps {
  remove(ids?: number[]): void;
  /** Delete a space map tile from the context menu. */
  removeTile(tile: { session: number; id: number }): void;
  copy(cut: boolean, chosen?: number[]): void;
  /** Copy or cut a space map tile from the context menu. */
  copyTile(tile: { session: number; id: number }, cut: boolean): void;
  /** `into`: paste into the selected folder instead of the open folder. */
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
  /** Permanently delete items; call only after user confirmation. */
  destroy(session: number, ids: number[]): void;
  drop(paths: string[], target: DropTarget, effect?: DropEffect): void;
  status?: OpSummary;
  /** A command is still running. */
  busy: boolean;
  can: { edit: boolean; rename: boolean; paste: boolean; create: boolean };
}

export function useFileOps(context: FileOpsContext): FileOps {
  const [status, setStatus] = useState<OpSummary>();
  const [running, setRunning] = useState(0);
  // Long-running command; use the latest screen state when it finishes.
  const latest = useLatest(context);
  const { ipc, session, ids, searching, onMap, space } = context;
  const can = {
    edit: onMap ? !!space : session !== undefined && ids.length > 0,
    // Batch rename only works within a single folder.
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
        // Selected folder tile receives the paste; otherwise the currently viewed folder.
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
