import { t } from "../i18n";
import { type MenuCommand, visibleEntries } from "../menu/commands";
import { Menu, type Point } from "../menu/Menu";
import type { NewType } from "../ipc";
import { iconOf } from "../listing/kinds";
import type { FileOps } from "./useFileOps";

/** Context menu for right-clicking empty list space: commands that need no selection. */
export function BlankMenu({ at, ops, types = [], hidden = [], onWindows, onClose }: { at: Point; ops: FileOps; types?: NewType[]; hidden?: readonly MenuCommand[]; onWindows(): void; onClose(): void }) {
  const disabled = !ops.can.create;
  return (
    <Menu
      at={at}
      label={t("Lệnh cho thư mục này")}
      onClose={onClose}
      entries={visibleEntries([
        { id: "paste", label: t("Dán"), icon: "paste", keys: "Ctrl V", disabled: !ops.can.paste, run: () => ops.paste() },
        "-",
        { id: "newFolder", label: t("Thư mục mới"), icon: "folder", keys: "Ctrl Shift N", disabled, run: () => ops.create(true) },
        { id: "newText", label: t("Tệp văn bản mới"), icon: "doc", disabled, run: () => ops.create(false) },
        ...types.map(({ ext, label }) => ({ id: "newTypes" as const, label: t(label), icon: iconOf({ kind: "file", ext }), disabled, run: () => ops.createFrom(ext, t(label)) })),
        { id: "shortcut", label: t("Lối tắt…"), icon: "link", disabled, run: () => ops.createShortcut() },
        "-",
        { label: t("Menu Windows đầy đủ…"), icon: "more", disabled, run: onWindows },
      ], hidden)}
    />
  );
}
