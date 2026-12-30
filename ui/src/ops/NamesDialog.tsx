import { useState } from "react";
import { t } from "../i18n";
import type { Ipc } from "../ipc";
import { useLoaded } from "../lib/hooks";
import { Dialog, Pending } from "./Dialog";

/** Suggested names, editable per row. Leaving one blank keeps the original filename. */
export function NamesDialog({ ipc, session, ids, onApply, onClose }: { ipc: Ipc; session: number; ids: number[]; onApply(ids: number[], names: string[]): void; onClose(): void }) {
  const found = useLoaded(() => ipc.suggestNames(session, ids), [ipc, session, ids]);
  const [typed, setTyped] = useState<Record<number, string>>({});
  const items = found.value ?? [];
  const nameOf = (item: (typeof items)[number]) => typed[item.id] ?? item.suggested ?? "";
  const changed = items.filter((item) => nameOf(item).trim() && nameOf(item).trim() !== item.name);
  return (
    <Dialog
      label={t("Gợi ý tên")}
      title={t("Gợi ý tên theo nội dung")}
      onClose={onClose}
      onSubmit={() => changed.length && onApply(changed.map((i) => i.id), changed.map((i) => nameOf(i).trim()))}
      actions={
        <button type="submit" className="primary" disabled={!changed.length}>
          {changed.length > 0 ? t("Đổi tên {0} file", changed.length) : t("Đổi tên")}
        </button>
      }
    >
      <Pending of={found} text={t("Đang đọc nội dung…")} />
      {found.value && items.length < ids.length && <p className="mute">{t("Mới đọc {0} trong {1} file đã chọn.", items.length, ids.length)}</p>}
      {found.value && (
        <table aria-label={t("Tên gợi ý")}>
          <tbody>
            {items.map((item) => (
              <tr key={item.id}>
                <td>{item.name}</td>
                <td>
                  <input
                    aria-label={t("Tên mới cho {0}", item.name)}
                    placeholder={item.suggested === null ? t("Không đọc được chữ để đặt tên") : ""}
                    value={nameOf(item)}
                    onChange={(e) => setTyped({ ...typed, [item.id]: e.target.value })}
                  />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </Dialog>
  );
}
