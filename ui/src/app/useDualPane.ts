import { useRef, useState } from "react";
import type { Ipc } from "../ipc";
import type { SideHandle } from "../listing/SidePane";
import { rowPaths } from "./rowPaths";
import type { Explorer } from "./useExplorer";

/** Second pane, opened at the folder active when toggled on. */
export function useDualPane(ipc: Ipc, explorer: Explorer) {
  const { atHome, onMap, searching, path, rows, selected, show, setProblem, failed } = explorer;
  const [dual, setDual] = useState<{ start: string; active: boolean }>();
  const [status, setStatus] = useState("");
  const pane = useRef<SideHandle>(null);

  /** Copy or move items from session `from` into the folder of session `to`. */
  const transfer = (from: number, ids: number[], to: number | undefined, move: boolean) => {
    if (to === undefined || !ids.length) return;
    setProblem("");
    rowPaths(ipc, from, ids)
      .then((paths) => ipc.fileDrop(paths, { session: to }, move ? "move" : "copy"))
      .then((summary) => setStatus(summary.message), failed);
  };
  return {
    open: !!dual,
    /** Dual pane only makes sense when the main pane shows a folder listing. */
    shown: !atHome && !onMap && !searching ? dual : undefined,
    pane,
    status,
    setStatus,
    transfer,
    /** Send selected items from the main pane to the second pane. */
    send(move: boolean) {
      if (rows.session !== undefined) transfer(rows.session, [...selected], pane.current?.session, move);
    },
    toggle() {
      if (dual) setDual(undefined);
      else if (!atHome) {
        show("list");
        setDual({ start: path, active: false });
      }
    },
    /** The active pane receives keyboard input. */
    focus(side: boolean) {
      if (dual && dual.active !== side) setDual({ ...dual, active: side });
    },
  };
}
