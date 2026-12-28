import { useEffect, useRef } from "react";
import type { DropTarget, Ipc } from "../ipc";

const MARK = "drop-over";

/** Nơi nhận ở dưới con trỏ: dòng thư mục, chỗ ghi sẵn đường dẫn, hoặc thư mục đang mở. */
function targetAt(x: number, y: number, session: number | undefined) {
  const at = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-drop-row], [data-drop], [data-drop-here], [data-pin-here]");
  if (!at) return;
  const { dropRow, drop, pinHere } = at.dataset;
  // Khung thứ hai có phiên của riêng nó.
  const other = at.closest<HTMLElement>("[data-drop-session]")?.dataset.dropSession;
  if (other !== undefined) session = Number(other);
  if (pinHere !== undefined) return { at, target: "pin" as const };
  if (dropRow !== undefined) return session === undefined ? undefined : { at, target: { session, id: Number(dropRow) } };
  if (drop !== undefined) return { at, target: { path: drop } };
  return session === undefined ? undefined : { at, target: { session } };
}

/** Nhận file kéo vào cửa sổ, từ app này hay app khác, và tô sáng nơi sẽ nhận. */
export function useDrop(
  ipc: Ipc,
  session: number | undefined,
  onDrop: (paths: string[], target: DropTarget) => void,
  onPin: (paths: string[]) => void,
  /** Kéo bằng chuột phải: hỏi người dùng muốn làm gì. */
  onAsk: (paths: string[], target: DropTarget, at: { x: number; y: number }) => void,
) {
  const latest = useRef({ session, onDrop, onPin, onAsk });
  latest.current = { session, onDrop, onPin, onAsk };
  useEffect(() => {
    let marked: Element | undefined;
    const mark = (next?: Element) => {
      marked?.classList.remove(MARK);
      marked = next;
      marked?.classList.add(MARK);
    };
    let gone = false;
    // Lúc thả thì nút đã nhả, nên phải hỏi khi còn đang kéo qua.
    let asked = false;
    let right = false;
    const stop = ipc.onDrop(({ type, paths, x, y }) => {
      // Hộp thoại đang mở thì không nhận gì.
      const found = type === "leave" || document.querySelector("[role=dialog]:not([hidden])") ? undefined : targetAt(x, y, latest.current.session);
      mark(type === "over" ? found?.at : undefined);
      if (type === "over" && !asked) {
        asked = true;
        void ipc.rightHeld().then((held) => (right = held), () => {});
      }
      const byRight = right;
      if (type !== "over") asked = right = false;
      if (gone || type !== "drop" || !found) return;
      if (found.target === "pin") latest.current.onPin(paths);
      else if (byRight) latest.current.onAsk(paths, found.target, { x, y });
      else latest.current.onDrop(paths, found.target);
    });
    return () => {
      gone = true;
      mark();
      void stop.then((off) => off());
    };
  }, [ipc]);
}
