import { useState } from "react";
import { type Entry, Menu, type Point } from "../menu/Menu";
import type { FileOps } from "./useFileOps";

/** Thanh lệnh có chữ; lệnh không dùng được thì mờ đi. */
export function CommandBar({ ops, onRename, menus = [] }: { ops: FileOps; onRename(): void; menus?: { label: string; entries: Entry[] }[] }) {
  const [menu, setMenu] = useState<{ at: Point; label: string }>();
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
      {menus.length > 0 && <span className="split" aria-hidden="true" />}
      {menus.map(({ label }) => (
        <button
          key={label}
          type="button"
          aria-haspopup="menu"
          onClick={(e) => {
            const { left, bottom } = e.currentTarget.getBoundingClientRect();
            setMenu({ at: { x: left, y: bottom + 2 }, label });
          }}
        >
          {label}
        </button>
      ))}
      {menu && <Menu at={menu.at} label={menu.label} entries={menus.find((m) => m.label === menu.label)?.entries ?? []} onClose={() => setMenu(undefined)} />}
    </div>
  );
}
