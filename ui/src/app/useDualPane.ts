import { useRef, useState } from "react";
import type { Ipc } from "../ipc";
import type { SideHandle } from "../listing/SidePane";
import { rowPaths } from "./rowPaths";
import type { Explorer } from "./useExplorer";

/** Khung thứ hai, mở ở thư mục lúc bật. */
export function useDualPane(ipc: Ipc, explorer: Explorer) {
  const { atHome, onMap, searching, path, rows, selected, show, setProblem, failed } = explorer;
  const [dual, setDual] = useState<{ start: string; active: boolean }>();
  const [status, setStatus] = useState("");
  const pane = useRef<SideHandle>(null);

  /** Chép hay chuyển các mục của phiên `from` vào thư mục của phiên `to`. */
  const transfer = (from: number, ids: number[], to: number | undefined, move: boolean) => {
    if (to === undefined || !ids.length) return;
    setProblem("");
    rowPaths(ipc, from, ids)
      .then((paths) => ipc.fileDrop(paths, { session: to }, move ? "move" : "copy"))
      .then((summary) => setStatus(summary.message), failed);
  };
  return {
    open: !!dual,
    /** Hai khung chỉ có nghĩa khi khung chính là một danh sách thư mục. */
    shown: !atHome && !onMap && !searching ? dual : undefined,
    pane,
    status,
    setStatus,
    transfer,
    /** Đưa các mục đang chọn của khung chính sang khung thứ hai. */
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
    /** Khung đang được dùng thì nhận phím. */
    focus(side: boolean) {
      if (dual && dual.active !== side) setDual({ ...dual, active: side });
    },
  };
}
