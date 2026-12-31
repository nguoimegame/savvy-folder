import { useEffect, useState } from "react";
import { msg, t } from "../i18n";
import type { IconName } from "../Icon";
import { ItemMenu } from "../menu/ItemMenu";
import { type Entry, Menu } from "../menu/Menu";
import type { DropEffect } from "../ipc";
import { BlankMenu } from "../ops/BlankMenu";
import { itemEntries } from "./commands";
import type { AppApi } from "./useApp";

const DROPS: [DropEffect, string, IconName][] = [
  ["copy", msg("Chép vào đây"), "copy"],
  ["move", msg("Di chuyển vào đây"), "moveTo"],
  ["link", msg("Tạo lối tắt ở đây"), "link"],
];

/** Popup menus: for selected items, empty background, and after a right-click drag drop. */
export function Menus({ app }: { app: AppApi }) {
  const { ipc, prefs, explorer, actions } = app;
  const { rows, onMap, searching, itemMenu, setItemMenu, blankMenu, closeBlankMenu, setProblem, failed } = explorer;
  const { ops, dropped, setDropped, shellCommand, newTypes } = actions;
  const { session } = rows;
  // The menu is only valid while the table is still on the session from when it opened.
  const item = !onMap && itemMenu?.session === session ? itemMenu : undefined;
  const [targets, setTargets] = useState<{ of: typeof item; folders: string[] }>();
  const wanted = item && !prefs.menuHidden.includes("moveTo") ? item : undefined;
  useEffect(() => {
    if (!wanted) return;
    let stale = false;
    const got = (folders: string[]) => !stale && setTargets({ of: wanted, folders });
    // If the query fails, treat it as no destinations.
    ipc.moveTargets(wanted.session, wanted.ids).then(got, () => got([]));
    return () => {
      stale = true;
    };
  }, [ipc, wanted]);
  return (
    <>
      {item && (
        <ItemMenu
          key={`${item.session} ${item.ids} ${item.at.x} ${item.at.y}`}
          at={item.at}
          commands={itemEntries(app, item.session, item.ids, targets?.of === item ? targets?.folders : undefined)}
          hidden={prefs.menuHidden}
          shell={{
            load: () => ipc.menuLoad(item.session, item.ids),
            release: (token) => ipc.menuRelease(token),
            run: (token, chosen) => shellCommand(item.session, item.ids, ipc.menuRun(item.session, item.ids, token, chosen)),
            properties: () => {
              setProblem("");
              ipc.fileProperties(item.session, item.ids).catch(failed);
            },
            full: () => shellCommand(item.session, item.ids, ipc.showContextMenu(item.session, item.ids)),
          }}
          onClose={() => setItemMenu(undefined)}
        />
      )}
      {dropped && (
        <Menu
          at={dropped.at}
          label={t("Thả vào đây")}
          entries={[
            ...DROPS.map(([effect, label, icon]): Entry => ({ label: t(label), icon, run: () => ops.drop(dropped.paths, dropped.target, effect) })),
            "-",
            { label: t("Hủy"), icon: "close", run: () => {} },
          ]}
          onClose={() => setDropped(undefined)}
        />
      )}
      {blankMenu && !onMap && !searching && (
        <BlankMenu
          at={blankMenu}
          ops={ops}
          types={newTypes}
          hidden={prefs.menuHidden}
          onClose={closeBlankMenu}
          onWindows={() => session !== undefined && shellCommand(session, [], ipc.showFolderMenu(session))}
        />
      )}
    </>
  );
}
