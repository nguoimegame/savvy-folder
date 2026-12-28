import { useEffect, useState } from "react";
import type { Comparison, DiffStatus, Ipc, SfeError } from "../ipc";
import { formatSize } from "../listing/format";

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
  const [found, setFound] = useState<Comparison>();
  const [picked, setPicked] = useState(new Set<string>());
  const [error, setError] = useState("");
  useEffect(() => {
    ipc.compareFolders(left, right).then(setFound, (e: SfeError) => setError(e.message));
  }, [ipc, left, right]);
  const toggle = (rel: string) =>
    setPicked((old) => {
      const next = new Set(old);
      if (!next.delete(rel)) next.add(rel);
      return next;
    });
  const chosen = (allowed: DiffStatus[]) => (found?.diffs ?? []).filter((d) => picked.has(d.rel) && allowed.includes(d.status)).map((d) => d.rel);
  const [toRight, toLeft] = [chosen(fromLeft), chosen(fromRight)];
  return (
    <div className="confirm rename-many">
      <div role="dialog" aria-label="So sánh hai thư mục" tabIndex={-1} onKeyDown={(e) => e.key === "Escape" && onClose()}>
        <h2>So sánh hai thư mục</h2>
        <p className="mute">
          Trái: {left}
          <br />
          Phải: {right}
        </p>
        {!found && !error && <p className="mute">Đang so…</p>}
        {error && <p role="alert">{error}</p>}
        {found && !found.diffs.length && <p>Hai thư mục giống nhau.</p>}
        {found && !found.complete && <p className="mute">Thư mục quá lớn, mới so được một phần.</p>}
        {!!found?.diffs.length && (
          <table aria-label="Khác biệt">
            <tbody>
              {found.diffs.map((d) => (
                <tr key={d.rel}>
                  <td>
                    <label className="check">
                      <input type="checkbox" checked={picked.has(d.rel)} onChange={() => toggle(d.rel)} />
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
        <div className="confirm-actions">
          <button type="button" className="secondary" autoFocus onClick={onClose}>
            Đóng
          </button>
          <button type="button" className="secondary" disabled={!found?.diffs.length} onClick={() => setPicked(new Set(found!.diffs.map((d) => d.rel)))}>
            Chọn tất cả
          </button>
          <button type="button" className="primary" disabled={!toLeft.length} onClick={() => onSync(right, left, toLeft)}>
            ◀ Chép sang trái {toLeft.length || ""}
          </button>
          <button type="button" className="primary" disabled={!toRight.length} onClick={() => onSync(left, right, toRight)}>
            Chép sang phải {toRight.length || ""} ▶
          </button>
        </div>
      </div>
    </div>
  );
}
