import { useState } from "react";
import { t } from "../i18n";
import type { Ipc } from "../ipc";
import { useLoaded } from "../lib/hooks";
import { flipped } from "../lib/sets";
import { formatSize } from "../listing/format";
import { Dialog, Pending } from "./Dialog";
import { Thumb, useQueue } from "./thumbs";

/** Blurry or dark pictures. None are preselected: softness and darkness can be intended. */
export function PoorPhotosDialog({ ipc, path, onApply, onClose }: { ipc: Ipc; path: string; onApply(chosen: number[]): void; onClose(): void }) {
  const search = useLoaded(() => ipc.findPoorPhotos(path), [ipc, path]);
  const photos = search.value?.photos.map((photo, index) => ({ ...photo, index }));
  const [picked, setPicked] = useState(new Set<number>());
  const ask = useQueue();
  const bytes = photos?.reduce((sum, p) => sum + (picked.has(p.index) ? p.size : 0), 0) ?? 0;
  const groups = [
    { title: t("Ảnh mờ"), list: photos?.filter((p) => !p.dark) ?? [] },
    { title: t("Ảnh thiếu sáng"), list: photos?.filter((p) => p.dark) ?? [] },
  ];
  return (
    <Dialog
      label={t("Ảnh mờ, thiếu sáng")}
      title={t("Ảnh mờ, thiếu sáng trong thư mục này")}
      onClose={onClose}
      actions={
        <button type="button" className="primary" disabled={!picked.size} onClick={() => onApply([...picked])}>
          {picked.size > 0 ? t("Vào Thùng rác {0} file ({1})", picked.size, formatSize(bytes)) : t("Vào Thùng rác")}
        </button>
      }
    >
      <Pending of={search} text={t("Đang xem ảnh…")} />
      {photos && !photos.length && <p className="mute">{t("Không thấy ảnh nào mờ hay thiếu sáng.")}</p>}
      {!!photos?.length && <p className="mute">{t("App chỉ đoán theo độ nét và độ sáng. Hãy xem lại trước khi xóa.")}</p>}
      {search.value && !search.value.complete && <p className="mute">{t("Thư mục quá lớn, mới xét được một phần.")}</p>}
      <div className="groups">
        {groups
          .filter((group) => group.list.length)
          .map(({ title, list }) => (
            <fieldset key={title}>
              <legend>
                {title}{" "}
                <button type="button" className="secondary" onClick={() => setPicked(new Set([...picked, ...list.map((p) => p.index)]))}>
                  {t("Chọn tất cả")}
                </button>
              </legend>
              {list.map((photo) => (
                <label key={photo.path} className="check">
                  <input type="checkbox" aria-label={photo.path} checked={picked.has(photo.index)} onChange={() => setPicked(flipped(picked, photo.index))} />
                  <Thumb ask={ask} name={photo.path} load={() => ipc.poorPhotoThumb(photo.index)} />
                  <span>
                    {photo.path} <small className="mute">{formatSize(photo.size)}</small>
                  </span>
                </label>
              ))}
            </fieldset>
          ))}
      </div>
    </Dialog>
  );
}
