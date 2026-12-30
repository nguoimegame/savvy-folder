import { useEffect, useRef, useState } from "react";
import type { Ipc, Row } from "../ipc";
import { useLoaded, useWindowEvent } from "../lib/hooks";
import type { Explorer } from "./useExplorer";

const NONE: ReadonlySet<number> = new Set();

/** Known information about the selected items. */
export function useSelection(ipc: Ipc, explorer: Explorer) {
  const { rows, selected, setSelected, only, searching, onMap, atHome, current } = explorer;
  const { session, version } = rows;

  /** Total size of selected items; unknown if a folder is included. */
  const size = useLoaded(
    async () => (searching || session === undefined || !selected.size ? null : ipc.sizeOf(session, [...selected])),
    [ipc, selected, session, version, searching],
  ).value;

  // Remember the previewed row so the viewer does not flicker when the list re-sorts.
  const picked = useRef<{ session: number; row: Row }>(undefined);
  const one = only === undefined ? undefined : rows.find(only);
  if (one && session !== undefined) picked.current = { session, row: one };
  const viewed = picked.current?.row.id === only && picked.current?.session === session ? picked.current : undefined;

  /** Cut items, drawn dimmed. Re-query on window focus: another app may have changed the clipboard. */
  const [clipTick, setClipTick] = useState(0);
  const clipboardChanged = () => setClipTick((n) => n + 1);
  useWindowEvent("focus", clipboardChanged);
  const [cut, setCut] = useState<ReadonlySet<number>>(NONE);
  useEffect(() => {
    if (searching || session === undefined) return setCut(NONE);
    let stale = false;
    ipc.cutIds(session).then((ids) => !stale && setCut(new Set(ids)), () => {});
    return () => void (stale = true);
  }, [ipc, session, version, clipTick, searching]);

  /** Quick Look active. Only previews a single table item; closes if selection changes. */
  const [peeking, setPeeking] = useState(false);
  useEffect(() => {
    if (selected.size !== 1 || onMap || atHome) setPeeking(false);
  }, [selected, onMap, atHome]);

  const selectAll = (invert: boolean) => {
    if (session === undefined || !rows.total) return;
    void rows.idsIn(0, rows.total - 1).then(
      (ids) => current.current === session && setSelected(new Set(invert ? ids.filter((id) => !selected.has(id)) : ids)),
      () => {},
    );
  };

  return { one, viewed, size, cut, clipboardChanged, peeking, setPeeking, selectAll };
}
