import { useState } from "react";
import type { DiffStatus, Ipc } from "../ipc";
import { useLoaded } from "../lib/hooks";
import { flipped } from "../lib/sets";
import { formatSize } from "../listing/format";
import { Dialog, Pending } from "./Dialog";

const STATUS: Record<DiffStatus, string> = {
  onlyLeft: "Chỉ có bên trái",
  onlyRight: "Chỉ có bên phải",
  newerLeft: "Bên trái mới hơn",
  newerRight: "Bên phải mới hơn",
  different: "Khác nhau",
};
const fromLeft: DiffStatus[] = ["onlyLeft", "newerLeft", "different"];
const fromRight: DiffStatus[] = ["onlyRight", "newerRight", "different"];

/** Khác biệt giữa hai khung; chép những dòng đã chọn sang một bên. Không xóa gì. */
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
      label="So sánh hai thư mục"
      close="Đóng"
      onClose={onClose}
      actions={
        <>
          <button type="button" className="secondary" disabled={!found?.diffs.length} onClick={() => setPicked(new Set(found!.diffs.map((d) => d.rel)))}>
            Chọn tất cả
          </button>
          <button type="button" className="primary" disabled={!toLeft.length} onClick={() => onSync(right, left, toLeft)}>
            ◀ Chép sang trái {toLeft.length || ""}
          </button>
          <button type="button" className="primary" disabled={!toRight.length} onClick={() => onSync(left, right, toRight)}>
            Chép sang phải {toRight.length || ""} ▶
          </button>
        </>
      }
    >
      <p className="mute">
        Trái: {left}
        <br />
        Phải: {right}
      </p>
      <Pending of={comparison} text="Đang so…" />
      {found && !found.diffs.length && <p>Hai thư mục giống nhau.</p>}
      {found && !found.complete && <p className="mute">Thư mục quá lớn, mới so được một phần.</p>}
      {!!found?.diffs.length && (
        <table aria-label="Khác biệt">
          <tbody>
            {found.diffs.map((d) => (
              <tr key={d.rel}>
                <td>
                  <label className="check">
                    <input type="checkbox" checked={picked.has(d.rel)} onChange={() => setPicked(flipped(picked, d.rel))} />
                    {d.rel}
                  </label>
                </td>
                <td>{STATUS[d.status]}</td>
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
