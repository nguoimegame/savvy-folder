import { useState } from "react";
import type { Ipc } from "../ipc";
import { loadShelf, saveShelf } from "../ops/Shelf";
import { rowPaths } from "./rowPaths";
import type { Explorer } from "./useExplorer";

/** Giá tạm: gom file từ nhiều nơi rồi thả một lần. */
export function useShelf(ipc: Ipc, { rows, listing, selected, setProblem, failed }: Explorer) {
  const [paths, setPaths] = useState(loadShelf);
  const change = (next: string[]) => (setPaths(next), saveShelf(next));
  return {
    paths,
    /** Thêm các mục đang chọn. */
    add() {
      if (rows.session === undefined || !selected.size) return;
      rowPaths(ipc, rows.session, selected).then((more) => change([...new Set([...paths, ...more])]), failed);
    },
    remove: (gone: string) => change(paths.filter((p) => p !== gone)),
    clear: () => change([]),
    /** Thả mọi thứ vào thư mục đang mở. */
    drop(effect: "copy" | "move") {
      setProblem("");
      ipc.fileDrop(paths, { session: listing.session }, effect).then((summary) => {
        setProblem(summary.message);
        if (effect === "move") change([]);
      }, failed);
    },
  };
}
