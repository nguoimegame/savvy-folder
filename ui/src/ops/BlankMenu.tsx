import { type MenuCommand, visibleEntries } from "../menu/commands";
import { Menu, type Point } from "../menu/Menu";
import type { NewType } from "../ipc";
import type { FileOps } from "./useFileOps";

/** Menu khi bấm phải vào vùng trống của danh sách: các lệnh không cần chọn gì. */
export function BlankMenu({ at, ops, types = [], hidden = [], onWindows, onClose }: { at: Point; ops: FileOps; types?: NewType[]; hidden?: readonly MenuCommand[]; onWindows(): void; onClose(): void }) {
  const disabled = !ops.can.create;
  return (
    <Menu
      at={at}
      label="Lệnh cho thư mục này"
      onClose={onClose}
      entries={visibleEntries([
        { id: "paste", label: "Dán", icon: "paste", keys: "Ctrl V", disabled: !ops.can.paste, run: () => ops.paste() },
        "-",
        { id: "newFolder", label: "Thư mục mới", icon: "folder", keys: "Ctrl Shift N", disabled, run: () => ops.create(true) },
        { id: "newText", label: "Tệp văn bản mới", icon: "doc", disabled, run: () => ops.create(false) },
        ...types.map(({ ext, label }) => ({ id: "newTypes" as const, label, icon: "doc" as const, disabled, run: () => ops.createFrom(ext) })),
        { id: "shortcut", label: "Lối tắt…", disabled, run: () => ops.createShortcut() },
        "-",
        { label: "Menu Windows đầy đủ…", disabled, run: onWindows },
      ], hidden)}
    />
  );
}
