import { useEffect } from "react";
import type { DropTarget, Ipc } from "../ipc";
import { useLatest } from "../lib/hooks";

const MARK = "drop-over";

/** Drop target under the cursor: a folder row, an element with a preset path, or the open folder. */
function targetAt(x: number, y: number, session: number | undefined) {
  const at = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-drop-row], [data-drop], [data-drop-here], [data-pin-here]");
  if (!at) return;
  const { dropRow, drop, pinHere } = at.dataset;
  // The second pane has its own session.
  const other = at.closest<HTMLElement>("[data-drop-session]")?.dataset.dropSession;
  if (other !== undefined) session = Number(other);
  if (pinHere !== undefined) return { at, target: "pin" as const };
  if (dropRow !== undefined) return session === undefined ? undefined : { at, target: { session, id: Number(dropRow) } };
  if (drop !== undefined) return { at, target: { path: drop } };
  return session === undefined ? undefined : { at, target: { session } };
}

/** Accept files dropped into the window from this app or others, and highlight the drop target. */
export function useDrop(
  ipc: Ipc,
  session: number | undefined,
  onDrop: (paths: string[], target: DropTarget) => void,
  onPin: (paths: string[]) => void,
  /** Right-click drag: ask the user what action to take. */
  onAsk: (paths: string[], target: DropTarget, at: { x: number; y: number }) => void,
) {
  const latest = useLatest({ session, onDrop, onPin, onAsk });
  useEffect(() => {
    let marked: Element | undefined;
    const mark = (next?: Element) => {
      marked?.classList.remove(MARK);
      marked = next;
      marked?.classList.add(MARK);
    };
    let gone = false;
    // The mouse button is already released on drop, so check it while dragging over.
    let asked = false;
    let right = false;
    const stop = ipc.onDrop(({ type, paths, x, y }) => {
      // Ignore drops while a dialog is open.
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
