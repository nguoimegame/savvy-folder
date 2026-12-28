import { useState } from "react";
import { type Entry, Menu, type Point } from "../menu/Menu";
import type { FileOps } from "./useFileOps";

/** Thanh lệnh có chữ; lệnh không dùng được thì mờ đi. */
export function CommandBar({ ops, onRename, views }: { ops: FileOps; onRename(): void; views?: Entry[] }) {
  const [menu, setMenu] = useState<Point>();
  const command = (label: string, enabled: boolean, run: () => void, keys: string) => (
    <button type="button" disabled={!enabled} title={`${label} (${keys})`} onClick={run}>
      {label}
    </button>
  );
  const pick = (folder: boolean) => (e: React.MouseEvent) => {
    e.currentTarget.closest("details")!.open = false;
    ops.create(folder);
  };
  return (
    <div className="commands" role="toolbar" aria-label="Lệnh">
      <details className={ops.can.paste ? "new" : "new off"}>
        <summary>Mới ▾</summary>
        <div>
          <button type="button" disabled={!ops.can.paste} onClick={pick(true)}>
            Thư mục mới
          </button>
          <button type="button" disabled={!ops.can.paste} onClick={pick(false)}>
            Tệp văn bản mới
          </button>
        </div>
      </details>
      <span className="split" aria-hidden="true" />
      {command("Cắt", ops.can.edit, () => ops.copy(true), "Ctrl X")}
      {command("Chép", ops.can.edit, () => ops.copy(false), "Ctrl C")}
      {command("Dán", ops.can.paste, () => ops.paste(), "Ctrl V")}
      {command("Đổi tên", ops.can.rename, onRename, "F2")}
      {command("Xóa", ops.can.edit, () => ops.remove(), "Delete")}
      {views && (
        <>
          <span className="split" aria-hidden="true" />
          <button
            type="button"
            aria-haspopup="menu"
            onClick={(e) => {
              const { left, bottom } = e.currentTarget.getBoundingClientRect();
              setMenu({ x: left, y: bottom + 2 });
            }}
          >
            Kiểu xem
          </button>
          {menu && <Menu at={menu} label="Kiểu xem" entries={views} onClose={() => setMenu(undefined)} />}
        </>
      )}
    </div>
  );
}
