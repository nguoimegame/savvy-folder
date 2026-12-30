import { useState } from "react";
import type { Ipc } from "../ipc";
import { loadShelf, saveShelf } from "../ops/Shelf";
import { rowPaths } from "./rowPaths";
import type { Explorer } from "./useExplorer";

/** Shelf: collect files from multiple locations and drop them at once. */
export function useShelf(ipc: Ipc, { rows, listing, selected, setProblem, failed }: Explorer) {
  const [paths, setPaths] = useState(loadShelf);
  const change = (next: string[]) => (setPaths(next), saveShelf(next));
  return {
    paths,
    /** Add selected items. */
    add() {
      if (rows.session === undefined || !selected.size) return;
      rowPaths(ipc, rows.session, selected).then((more) => change([...new Set([...paths, ...more])]), failed);
    },
    remove: (gone: string) => change(paths.filter((p) => p !== gone)),
    clear: () => change([]),
    /** Drop everything into the current folder. */
    drop(effect: "copy" | "move") {
      setProblem("");
      ipc.fileDrop(paths, { session: listing.session }, effect).then((summary) => {
        setProblem(summary.message);
        if (effect === "move") change([]);
      }, failed);
    },
  };
}
