import { useEffect, useState } from "react";
import { formatSize } from "../listing/format";
import type { CleanupItem, Ipc, SfeError } from "../ipc";

/** Duyệt đề xuất dọn thư mục. Không có gì chạy cho tới khi bấm Áp dụng. */
export function CleanupDialog({ ipc, session, onApply, onClose }: { ipc: Ipc; session: number; onApply(names: string[]): void; onClose(): void }) {
  const [items, setItems] = useState<CleanupItem[]>();
  const [dropped, setDropped] = useState<Set<string>>(new Set());
  const [error, setError] = useState("");
  useEffect(() => void ipc.cleanupSuggest(session).then(setItems, (e: SfeError) => setError(e.message)), [ipc, session]);
  const chosen = (items ?? []).filter((i) => !dropped.has(i.name));
  const toggle = (name: string) =>
    setDropped((old) => {
      const next = new Set(old);
      if (!next.delete(name)) next.add(name);
      return next;
    });
  return (
    <div className="confirm rename-many">
      <div role="dialog" aria-label="Dọn thư mục" tabIndex={-1} onKeyDown={(e) => e.key === "Escape" && onClose()}>
        <h2>Dọn thư mục này</h2>
        {!items && !error && <p className="mute">Đang xem thư mục…</p>}
        {error && <p role="alert">{error}</p>}
        {items && !items.length && <p className="mute">Không thấy gì cần dọn.</p>}
        {!!items?.length && (
          <table aria-label="Đề xuất">
            <tbody>
              {items.map((item) => (
                <tr key={item.name}>
                  <td>
                    <label className="check">
                      <input type="checkbox" checked={!dropped.has(item.name)} onChange={() => toggle(item.name)} />
                      {item.name}
                    </label>
                  </td>
                  <td>{item.folder ? `Chuyển vào ${item.folder}` : "Vào Thùng rác"}</td>
                  <td className="mute">{item.reason}</td>
                  <td>{formatSize(item.size)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
        <div className="confirm-actions">
          <button type="button" className="secondary" autoFocus onClick={onClose}>
            Hủy
          </button>
          <button type="button" className="primary" disabled={!chosen.length} onClick={() => onApply(chosen.map((i) => i.name))}>
            Áp dụng {chosen.length > 0 && chosen.length}
          </button>
        </div>
      </div>
    </div>
  );
}
