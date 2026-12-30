import { useState } from "react";
import { msg, t } from "../i18n";
import type { DiffStatus, Ipc } from "../ipc";
import { useLoaded } from "../lib/hooks";
import { flipped } from "../lib/sets";
import { formatSize } from "../listing/format";
import { Dialog, Pending } from "./Dialog";

const STATUS: Record<DiffStatus, string> = {
  onlyLeft: msg("Chỉ có bên trái"),
  onlyRight: msg("Chỉ có bên phải"),
  newerLeft: msg("Bên trái mới hơn"),
  newerRight: msg("Bên phải mới hơn"),
  different: msg("Khác nhau"),
};
const fromLeft: DiffStatus[] = ["onlyLeft", "newerLeft", "different"];
const fromRight: DiffStatus[] = ["onlyRight", "newerRight", "different"];

/** Differences between two panes; copy selected rows to one side. Nothing is deleted. */
export function CompareDialog({ ipc, left, right, onSync, onClose }: {
  ipc: Ipc;
  left: string;
  right: string;
  onSync(from: string, to: string, rels: string[]): void;
  onClose(): void;
}) {
  const comparison = useLoaded(() => ipc.compareFolders(left, right), [ipc, left, right]);
  const found = comparison.value;
  const [picked, setPicked] = useState(new Set<string>());
  const chosen = (allowed: DiffStatus[]) => (found?.diffs ?? []).filter((d) => picked.has(d.rel) && allowed.includes(d.status)).map((d) => d.rel);
  const [toRight, toLeft] = [chosen(fromLeft), chosen(fromRight)];
  return (
    <Dialog
      label={t("So sánh hai thư mục")}
      close={t("Đóng")}
      onClose={onClose}
      actions={
        <>
          <button type="button" className="secondary" disabled={!found?.diffs.length} onClick={() => setPicked(new Set(found!.diffs.map((d) => d.rel)))}>
            {t("Chọn tất cả")}
          </button>
          <button type="button" className="primary" disabled={!toLeft.length} onClick={() => onSync(right, left, toLeft)}>
            {toLeft.length ? t("◀ Chép sang trái {0}", toLeft.length) : t("◀ Chép sang trái")}
          </button>
          <button type="button" className="primary" disabled={!toRight.length} onClick={() => onSync(left, right, toRight)}>
            {toRight.length ? t("Chép sang phải {0} ▶", toRight.length) : t("Chép sang phải ▶")}
          </button>
        </>
      }
    >
      <p className="mute">
        {t("Trái: {0}", left)}
        <br />
        {t("Phải: {0}", right)}
      </p>
      <Pending of={comparison} text={t("Đang so…")} />
      {found && !found.diffs.length && <p>{t("Hai thư mục giống nhau.")}</p>}
      {found && !found.complete && <p className="mute">{t("Thư mục quá lớn, mới so được một phần.")}</p>}
      {!!found?.diffs.length && (
        <table aria-label={t("Khác biệt")}>
          <tbody>
            {found.diffs.map((d) => (
              <tr key={d.rel}>
                <td>
                  <label className="check">
                    <input type="checkbox" checked={picked.has(d.rel)} onChange={() => setPicked(flipped(picked, d.rel))} />
                    {d.rel}
                  </label>
                </td>
                <td>{t(STATUS[d.status])}</td>
                <td>{d.leftSize === null ? "" : formatSize(d.leftSize)}</td>
                <td>{d.rightSize === null ? "" : formatSize(d.rightSize)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </Dialog>
  );
}
