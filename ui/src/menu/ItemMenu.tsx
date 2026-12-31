import { useEffect, useRef, useState } from "react";
import { t, tm } from "../i18n";
import type { LoadedMenu, MenuItem, SfeError } from "../ipc";
import { type MenuCommand, visibleEntries } from "./commands";
import { type Command, type Entry, Menu, type Point } from "./Menu";

/** Windows context menu commands for the right-clicked items. */
export interface Shell {
  load(): Promise<LoadedMenu>;
  release(token: number): Promise<void>;
  run(token: number, item: number): void;
  properties(): void;
  /** Open the Windows context menu. */
  full(): void;
}

const entriesOf = (items: MenuItem[], run: (item: number) => void): Entry[] =>
  items.map((item) =>
    item.separator
      ? "-"
      : {
          label: item.title,
          image: item.icon,
          disabled: item.disabled,
          checked: item.checked,
          run: () => run(item.id),
          items: item.children.length ? entriesOf(item.children, run) : undefined,
        },
  );

/**
 * Context menu for files, folders, or space map tiles. Shows app commands immediately; third-party
 * commands load afterward.
 */
export function ItemMenu({ at, commands, shell, hidden = [], onClose }: { at: Point; commands: Entry[]; shell: Shell; hidden?: readonly MenuCommand[]; onClose(): void }) {
  const [others, setOthers] = useState<Command["items"]>(() => t("Đang tải…"));
  // Each right-click mounts a new `ItemMenu`, so keep that invocation's commands unchanged.
  const first = useRef(shell);
  const wanted = !hidden.includes("others");
  useEffect(() => {
    if (!wanted) return;
    const { load, release, run } = first.current;
    let gone = false;
    let token: number | undefined;
    const drop = (token: number) => void release(token).catch(() => {});
    load().then(
      (menu) => {
        if (gone) return drop(menu.token);
        token = menu.token;
        const start = (item: number) => {
          token = undefined; // command takes ownership of the menu; releasing now could race ahead of it
          run(menu.token, item);
        };
        setOthers(menu.items.length ? entriesOf(menu.items, start) : t("Không có lệnh nào khác"));
      },
      (e: SfeError) => !gone && setOthers(tm(e.message)),
    );
    return () => {
      gone = true;
      // Command runs right after the menu closes: let it claim the menu first.
      queueMicrotask(() => token !== undefined && drop(token));
    };
  }, [wanted]);
  const entries: Entry[] = [
    ...commands,
    "-",
    { id: "properties", label: t("Thuộc tính"), icon: "info", run: shell.properties },
    { id: "others", label: t("Ứng dụng khác"), icon: "apps", items: others },
    { label: t("Menu Windows đầy đủ…"), icon: "more", run: shell.full },
  ];
  return <Menu at={at} label={t("Lệnh cho mục đang chọn")} entries={visibleEntries(entries, hidden)} onClose={onClose} />;
}
