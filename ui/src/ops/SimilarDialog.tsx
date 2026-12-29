import { useState } from "react";
import { t } from "../i18n";
import type { Ipc, SimilarFound } from "../ipc";
import { useLoaded } from "../lib/hooks";
import { flipped } from "../lib/sets";
import { formatSize } from "../listing/format";
import { Dialog, Pending } from "./Dialog";

function Thumb({ ipc, group, index }: { ipc: Ipc; group: number; index: number }) {
  const image = useLoaded(() => ipc.similarThumb(group, index), [ipc, group, index]).value;
  return image ? <img src={image} alt="" width={96} height={96} style={{ objectFit: "contain" }} /> : null;
}

/** Ảnh gần giống theo nhóm. Không chọn sẵn tấm nào: người dùng phải tự nhìn rồi mới bỏ. */
export function SimilarDialog({ ipc, path, onApply, onClose }: { ipc: Ipc; path: string; onApply(chosen: [number, number][]): void; onClose(): void }) {
  const search = useLoaded(() => ipc.findSimilar(path), [ipc, path]);
  const found = search.value;
  const [picked, setPicked] = useState(new Set<string>());
  const chosen = [...picked].map((key) => key.split(":").map(Number) as [number, number]);
  const bytes = chosen.reduce((sum, [g, f]) => sum + (found?.groups[g][f].size ?? 0), 0);
  const others = (group: SimilarFound["groups"][number], g: number) => setPicked(new Set([...picked, ...group.slice(1).map((_, j) => `${g}:${j + 1}`)]));
  return (
    <Dialog
      label={t("Ảnh gần giống")}
      title={t("Ảnh gần giống trong thư mục này")}
      onClose={onClose}
      actions={
        <button type="button" className="primary" disabled={!picked.size} onClick={() => onApply(chosen)}>
          {picked.size > 0 ? t("Vào Thùng rác {0} file ({1})", picked.size, formatSize(bytes)) : t("Vào Thùng rác")}
        </button>
      }
    >
      <Pending of={search} text={t("Đang so ảnh…")} />
      {found && !found.groups.length && <p className="mute">{t("Không thấy ảnh nào gần giống nhau.")}</p>}
      {found && !found.complete && <p className="mute">{t("Thư mục quá lớn, mới xét được một phần.")}</p>}
      {!!found?.groups.length && (
        <div className="groups">
          {found.groups.map((group, g) => (
            <fieldset key={group[0].path}>
              <legend>
                {t("{0} ảnh gần giống", group.length)}{" "}
                <button type="button" className="secondary" onClick={() => others(group, g)}>
                  {t("Chọn mọi tấm trừ tấm nên giữ")}
                </button>
              </legend>
              {group.map((file, f) => (
                <label key={file.path} className="check">
                  <input type="checkbox" aria-label={file.path} checked={picked.has(`${g}:${f}`)} onChange={() => setPicked(flipped(picked, `${g}:${f}`))} />
                  <Thumb ipc={ipc} group={g} index={f} />
                  <span>
                    {file.path}
                    <small className="mute">
                      {" "}
                      {file.width}×{file.height}, {formatSize(file.size)}
                      {f === 0 && `, ${t("nên giữ")}`}
                    </small>
                  </span>
                </label>
              ))}
            </fieldset>
          ))}
        </div>
      )}
    </Dialog>
  );
}
