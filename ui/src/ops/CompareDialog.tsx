import { useEffect, useRef, useState } from "react";
import { t, tm } from "../i18n";
import type { CompareSide, DiffStatus, Ipc, Theme } from "../ipc";
import { useLoaded } from "../lib/hooks";
import { Frame } from "../viewer/Frame";
import type { Request } from "../viewer/protocol";
import { ConfirmDialog } from "./ConfirmDialog";
import { Pending } from "./Dialog";

const isSide = (side: unknown): side is CompareSide => side === "left" || side === "right";
/** Whether an item with this status exists on `side`. */
const on = (side: CompareSide, status: DiffStatus) => status !== (side === "left" ? "onlyRight" : "onlyLeft");

/**
 * Two files or two folders side by side, drawn by a compare extension. The extension reads only
 * these two files, or files the app listed inside these two folders, and copies only after the user
 * confirms here.
 */
export function CompareDialog({ ipc, theme, left, right, onClose }: { ipc: Ipc; theme?: Theme; left: string; right: string; onClose(): void }) {
  const roots = { left, right };
  const loaded = useLoaded(() => Promise.all([ipc.comparer(), ipc.comparePair(left, right)]), [ipc, left, right]);
  const [failure, setFailure] = useState("");
  const [note, setNote] = useState("");
  const [asked, setAsked] = useState<{ to: CompareSide; rels: string[]; answer(yes: boolean): void }>();
  /** Items the extension has been told about. */
  const listed = useRef(new Map<string, { status: DiffStatus; isFolder: boolean }>());
  useEffect(() => () => void ipc.compareStop().catch(() => {}), [ipc]);

  const [manifest, pair] = loaded.value ?? [];
  const folders = !!pair?.[0].isFolder;

  const lists = useRef(0);
  const list = async (content: boolean) => {
    const turn = ++lists.current;
    const found = await ipc.compareFolders(left, right, content);
    // A newer request stopped this one, so its result is incomplete.
    if (turn === lists.current) listed.current = new Map(found.diffs.map((d) => [d.rel, d]));
    return found;
  };
  const copy = async (to: CompareSide, rels: string[]) => {
    const yes = await new Promise<boolean>((answer) => setAsked({ to, rels, answer }));
    setAsked(undefined);
    if (!yes) return false;
    const from = to === "left" ? "right" : "left";
    setNote(tm((await ipc.syncFolders(roots[from], roots[to], rels)).message));
    return true;
  };
  const answer = (request: Request): Promise<unknown> | undefined => {
    if (request.type === "list") return folders ? list(request.content === true) : undefined;
    if (request.type === "read") {
      const { side, rel, offset, len } = request;
      if (!isSide(side) || typeof rel !== "string") return;
      const item = listed.current.get(rel);
      if (folders ? !item || item.isFolder || !on(side, item.status) : rel !== "") return;
      return ipc.readCompared(roots[side], rel, offset, len);
    }
    const { to, rels } = request;
    if (!folders || asked || !isSide(to) || !Array.isArray(rels) || !rels.length) return;
    const from = to === "left" ? "right" : "left";
    const known = rels.every((rel) => {
      const item = listed.current.get(rel);
      return item && on(from, item.status);
    });
    return known ? copy(to, [...new Set<string>(rels)]) : undefined;
  };

  return (
    <>
      <div className="confirm compare">
        <div role="dialog" aria-label={t("So sánh")} tabIndex={-1} onKeyDown={(e) => e.key === "Escape" && onClose()}>
          <header>
            <h2>{t("So sánh")}</h2>
            <span role="status" className="mute">{note}</span>
            <button type="button" className="secondary" autoFocus onClick={onClose}>
              {t("Đóng (Esc)")}
            </button>
          </header>
          <div className="compare-paths mute">
            <span title={left}>{left}</span>
            <span title={right}>{right}</span>
          </div>
          <Pending of={loaded} text={t("Đang so…")} />
          {failure && <p role="alert">{tm(failure)}</p>}
          {manifest === null && <p role="alert">{t("Chưa có extension so sánh.")}</p>}
          {manifest?.compare && pair && !failure && (
            <Frame
              manifest={manifest}
              page={manifest.compare}
              theme={theme}
              opening={{ left: pair[0], right: pair[1] }}
              answer={answer}
              onFail={setFailure}
              onClose={onClose}
              focus
            />
          )}
        </div>
      </div>
      {asked && (
        <ConfirmDialog
          title={asked.to === "left" ? t("◀ Chép sang trái {0}", asked.rels.length) : t("Chép sang phải {0} ▶", asked.rels.length)}
          text={asked.to === "left" ? t("Trái: {0}", left) : t("Phải: {0}", right)}
          items={asked.rels}
          action={t("Sao chép")}
          onConfirm={() => asked.answer(true)}
          onClose={() => asked.answer(false)}
        />
      )}
    </>
  );
}
