import { useState } from "react";
import { t, tm } from "../i18n";
import type { DiffLine, Ipc, SfeError } from "../ipc";
import { useLoaded } from "../lib/hooks";
import { flipped } from "../lib/sets";
import { formatDate, formatSize } from "../listing/format";
import { Dialog, Pending } from "./Dialog";

/** Versions of the same document. None are preselected: a similar name may not mean an older copy. */
export function VersionsDialog({ ipc, path, onApply, onClose }: { ipc: Ipc; path: string; onApply(chosen: [number, number][]): void; onClose(): void }) {
  const search = useLoaded(() => ipc.findVersions(path), [ipc, path]);
  const found = search.value;
  const [picked, setPicked] = useState(new Set<string>());
  const [diff, setDiff] = useState<{ title: string; lines?: DiffLine[]; cut?: boolean; identical?: boolean; problem?: string }>();
  const chosen = [...picked].map((key) => key.split(":").map(Number) as [number, number]);
  const compare = (group: number, older: number, title: string) => {
    setDiff({ title });
    ipc.diffVersions(group, older, 0).then(
      // Discard responses from earlier clicks.
      (got) => setDiff((now) => (now?.title === title ? { title, ...got } : now)),
      (e: SfeError) => setDiff((now) => (now?.title === title ? { title, problem: e.message } : now)),
    );
  };
  return (
    <Dialog
      label={t("Phiên bản tài liệu")}
      title={t("Các phiên bản tài liệu trong thư mục này")}
      onClose={onClose}
      actions={
        <button type="button" className="primary" disabled={!picked.size} onClick={() => onApply(chosen)}>
          {picked.size > 0 ? t("Vào Thùng rác {0} file ({1})", picked.size, formatSize(chosen.reduce((sum, [g, f]) => sum + (found?.groups[g]?.[f]?.size ?? 0), 0))) : t("Vào Thùng rác")}
        </button>
      }
    >
      <Pending of={search} text={t("Đang tìm…")} />
      {found && !found.groups.length && <p className="mute">{t("Không thấy tài liệu nào có nhiều phiên bản.")}</p>}
      {!!found?.groups.length && (
        <div className="groups">
          {found.groups.map((group, g) => (
            <fieldset key={group[0].name}>
              <legend>{t("{0} phiên bản", group.length)}</legend>
              {group.map((file, f) => (
                <div key={file.name}>
                  <label className="check">
                    <input type="checkbox" aria-label={file.name} checked={picked.has(`${g}:${f}`)} onChange={() => setPicked(flipped(picked, `${g}:${f}`))} />
                    <span>
                      {file.name}
                      <small className="mute">
                        {" "}
                        {formatDate(file.modifiedMs)}, {formatSize(file.size)}
                        {f === 0 && `, ${t("mới nhất")}`}
                      </small>
                    </span>
                  </label>
                  {f > 0 && (
                    <button type="button" className="secondary" aria-label={t("So {0} với bản mới nhất", file.name)} onClick={() => compare(g, f, file.name)}>
                      {t("So với bản mới nhất")}
                    </button>
                  )}
                </div>
              ))}
            </fieldset>
          ))}
        </div>
      )}
      {diff && (
        <section aria-label={t("Khác biệt")}>
          <h3>{t("Từ {0} đến bản mới nhất", diff.title)}</h3>
          {diff.problem && <p className="mute">{tm(diff.problem)}</p>}
          {diff.lines && !diff.lines.length && (
            <p className="mute">{t(diff.identical ? "Hai file giống hệt nhau." : "Không thấy chữ nào khác trong phần đã so, nhưng hai file vẫn khác nhau (định dạng, hình ảnh hay phần sau).")}</p>
          )}
          {!!diff.lines?.length && <pre>{diff.lines.map((line) => `${line.mark} ${line.text}`).join("\n")}</pre>}
          {diff.cut && <p className="mute">{t("File dài, mới so phần đầu.")}</p>}
        </section>
      )}
    </Dialog>
  );
}
