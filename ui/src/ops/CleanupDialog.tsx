import { useState } from "react";
import { useLoaded } from "../lib/hooks";
import { flipped } from "../lib/sets";
import { formatSize } from "../listing/format";
import type { Ipc } from "../ipc";
import { Dialog, Pending } from "./Dialog";

/** Duyệt đề xuất dọn thư mục. Không có gì chạy cho tới khi bấm Áp dụng. */
export function CleanupDialog({ ipc, session, onApply, onClose }: { ipc: Ipc; session: number; onApply(names: string[]): void; onClose(): void }) {
  const found = useLoaded(() => ipc.cleanupSuggest(session), [ipc, session]);
  const items = found.value;
  const [dropped, setDropped] = useState(new Set<string>());
  const chosen = (items ?? []).filter((i) => !dropped.has(i.name));
  return (
    <Dialog
      label="Dọn thư mục"
      title="Dọn thư mục này"
      onClose={onClose}
      actions={
        <button type="button" className="primary" disabled={!chosen.length} onClick={() => onApply(chosen.map((i) => i.name))}>
          Áp dụng {chosen.length > 0 && chosen.length}
        </button>
      }
    >
      <Pending of={found} text="Đang xem thư mục…" />
      {items && !items.length && <p className="mute">Không thấy gì cần dọn.</p>}
      {!!items?.length && (
        <table aria-label="Đề xuất">
          <tbody>
            {items.map((item) => (
              <tr key={item.name}>
                <td>
                  <label className="check">
                    <input type="checkbox" checked={!dropped.has(item.name)} onChange={() => setDropped(flipped(dropped, item.name))} />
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
    </Dialog>
  );
}
