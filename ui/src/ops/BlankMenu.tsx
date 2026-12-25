import { Menu, type Point } from "../menu/Menu";
import type { FileOps } from "./useFileOps";

/** Menu khi bấm phải vào vùng trống của danh sách: các lệnh không cần chọn gì. */
export function BlankMenu({ at, ops, onClose }: { at: Point; ops: FileOps; onClose(): void }) {
  const disabled = !ops.can.paste;
  return (
    <Menu
      at={at}
      label="Lệnh cho thư mục này"
      onClose={onClose}
      entries={[
        { label: "Dán", icon: "paste", keys: "Ctrl V", disabled, run: () => ops.paste() },
        "-",
        { label: "Thư mục mới", icon: "folder", keys: "Ctrl Shift N", disabled, run: () => ops.create(true) },
        { label: "Tệp văn bản mới", icon: "doc", disabled, run: () => ops.create(false) },
      ]}
    />
  );
}
