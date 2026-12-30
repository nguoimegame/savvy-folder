import { useEffect, useState } from "react";
import { msg, t } from "../i18n";
import type { Ipc, RoundupItem } from "../ipc";
import { useLoaded } from "../lib/hooks";
import { flipped } from "../lib/sets";
import { formatDate, formatSize } from "../listing/format";
import { Dialog, Pending } from "./Dialog";

/** `ready`: preselected because it can be re-downloaded or has an identical copy. */
const KINDS: { kind: RoundupItem["kind"]; title: string; ready: boolean }[] = [
  { kind: "installer", title: msg("Bộ cài"), ready: true },
  { kind: "duplicate", title: msg("File trùng"), ready: true },
  { kind: "oldVersion", title: msg("Phiên bản cũ"), ready: false },
  { kind: "unused", title: msg("Lâu không dùng"), ready: false },
];

function why(item: RoundupItem): string {
  if (item.kind === "installer") return item.program ? t("Đã cài {0}", item.program) : t("Đã cũ hơn 30 ngày");
  if (item.kind === "duplicate") return t("Giống hệt {0}", item.kept ?? "");
  if (item.kind === "oldVersion") return t("Có bản mới hơn: {0}", item.kept ?? "");
  return t("Dùng lần cuối {0}", formatDate(item.usedMs));
}

const sum = (items: RoundupItem[]) => items.reduce((all, i) => all + i.size, 0);

/** One place to review files in the folder that may be removable. Nothing is deleted until the button is clicked. */
export function RoundupDialog({ ipc, session, onApply, onClose }: { ipc: Ipc; session: number; onApply(names: string[]): void; onClose(): void }) {
  const found = useLoaded(() => ipc.roundupLook(session), [ipc, session]);
  const items = found.value;
  const [picked, setPicked] = useState(new Set<string>());
  useEffect(() => {
    const ready = new Set(KINDS.filter((k) => k.ready).map((k) => k.kind));
    setPicked(new Set(items?.filter((i) => ready.has(i.kind)).map((i) => i.name)));
  }, [items]);
  const chosen = items?.filter((i) => picked.has(i.name)) ?? [];
  return (
    <Dialog
      label={t("Tổng kết thư mục")}
      onClose={onClose}
      actions={
        <button type="button" className="primary" disabled={!chosen.length} onClick={() => onApply(chosen.map((i) => i.name))}>
          {chosen.length > 0 ? t("Vào Thùng rác {0} file ({1})", chosen.length, formatSize(sum(chosen))) : t("Vào Thùng rác")}
        </button>
      }
    >
      <Pending of={found} text={t("Đang xem thư mục…")} />
      {items && !items.length && <p className="mute">{t("Không thấy gì cần dọn.")}</p>}
      {!!items?.length && (
        <div className="groups">
          {KINDS.map(({ kind, title }) => {
            const mine = items.filter((i) => i.kind === kind);
            if (!mine.length) return null;
            const all = mine.every((i) => picked.has(i.name));
            const flipAll = () => {
              const next = new Set(picked);
              mine.forEach((i) => (all ? next.delete(i.name) : next.add(i.name)));
              setPicked(next);
            };
            return (
              <fieldset key={kind}>
                <legend>
                  <label className="check">
                    <input type="checkbox" checked={all} onChange={flipAll} />
                    {t("{0}: {1} file, {2}", t(title), mine.length, formatSize(sum(mine)))}
                  </label>
                </legend>
                <table aria-label={t(title)}>
                  <tbody>
                    {mine.map((item) => (
                      <tr key={item.name}>
                        <td>
                          <label className="check">
                            <input type="checkbox" checked={picked.has(item.name)} onChange={() => setPicked(flipped(picked, item.name))} />
                            {item.name}
                          </label>
                        </td>
                        <td className="mute">{why(item)}</td>
                        <td>{formatSize(item.size)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </fieldset>
            );
          })}
        </div>
      )}
    </Dialog>
  );
}
