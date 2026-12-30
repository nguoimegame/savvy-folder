import { useState } from "react";
import { t, tm } from "../i18n";
import { useLoaded } from "../lib/hooks";
import { flipped } from "../lib/sets";
import { formatSize } from "../listing/format";
import type { Ipc } from "../ipc";
import { Dialog, Pending } from "./Dialog";

/** Review folder cleanup suggestions. Nothing runs until Apply is clicked. */
export function CleanupDialog({ ipc, session, rules = false, onApply, onClose }: { ipc: Ipc; session: number; /** Suggestions from sorting rules instead of cleanup rules. */ rules?: boolean; onApply(names: string[]): void; onClose(): void }) {
  const found = useLoaded(() => (rules ? ipc.rulesPreview(session) : ipc.cleanupSuggest(session)), [ipc, session, rules]);
  const items = found.value;
  const [dropped, setDropped] = useState(new Set<string>());
  const chosen = (items ?? []).filter((i) => !dropped.has(i.name));
  return (
    <Dialog
      label={rules ? t("Sắp xếp theo luật") : t("Dọn thư mục")}
      title={rules ? t("Sắp xếp theo luật") : t("Dọn thư mục này")}
      onClose={onClose}
      actions={
        <button type="button" className="primary" disabled={!chosen.length} onClick={() => onApply(chosen.map((i) => i.name))}>
          {chosen.length > 0 ? t("Áp dụng {0}", chosen.length) : t("Áp dụng")}
        </button>
      }
    >
      <Pending of={found} text={t("Đang xem thư mục…")} />
      {items && !items.length && <p className="mute">{rules ? t("Không còn file nào khớp luật.") : t("Không thấy gì cần dọn.")}</p>}
      {!!items?.length && (
        <table aria-label={t("Đề xuất")}>
          <tbody>
            {items.map((item) => (
              <tr key={item.name}>
                <td>
                  <label className="check">
                    <input type="checkbox" checked={!dropped.has(item.name)} onChange={() => setDropped(flipped(dropped, item.name))} />
                    {item.name}
                  </label>
                </td>
                <td>{item.folder ? t("Chuyển vào {0}", item.folder) : t("Vào Thùng rác")}</td>
                <td className="mute">{tm(item.reason)}</td>
                <td>{formatSize(item.size)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </Dialog>
  );
}
