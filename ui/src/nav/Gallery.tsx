import { useCallback, useEffect, useState } from "react";
import { Icon } from "../Icon";
import type { Ipc, Photo, SfeError } from "../ipc";
import { type Point, Menu } from "../menu/Menu";

/** Vẽ từng đợt: mỗi ảnh thu nhỏ là một lần đọc file. */
const PAGE = 60;

const full = (photo: Photo) => `${photo.folder.replace(/\\$/, "")}\\${photo.name}`;

function Thumb({ ipc, path }: { ipc: Ipc; path: string }) {
  const [image, setImage] = useState<string | null>(null);
  useEffect(() => {
    let stale = false;
    void ipc.photoThumb(path).then((found) => !stale && setImage(found), () => {});
    return () => void (stale = true);
  }, [ipc, path]);
  return image ? <img src={image} alt="" draggable={false} /> : <Icon name="image" />;
}

/** Mọi ảnh trong thư mục Ảnh, mới nhất đứng đầu. */
export function Gallery({ ipc, reload, onReveal, onError }: { ipc: Ipc; reload: number; onReveal(folder: string, name: string): void; onError(message: string): void }) {
  const [photos, setPhotos] = useState<Photo[]>();
  const [shown, setShown] = useState(PAGE);
  const [menu, setMenu] = useState<{ at: Point; photo: Photo }>();
  const fail = useCallback((e: SfeError) => onError(e.message), [onError]);
  useEffect(() => {
    setShown(PAGE);
    ipc.gallery().then(setPhotos, (e: SfeError) => (setPhotos([]), fail(e)));
  }, [ipc, fail, reload]);
  const open = (photo: Photo) => void ipc.openPath(full(photo)).catch(fail);

  return (
    <section className="bin" aria-label="Gallery">
      {!photos ? <p>Đang đọc…</p> : !photos.length && <p>Thư mục Ảnh chưa có ảnh nào.</p>}
      <div className="gallery">
        {photos?.slice(0, shown).map((photo) => (
          <button
            key={full(photo)}
            type="button"
            title={full(photo)}
            aria-label={photo.name}
            onDoubleClick={() => open(photo)}
            onKeyDown={(e) => e.key === "Enter" && (e.preventDefault(), open(photo))}
            onContextMenu={(e) => {
              e.preventDefault();
              setMenu({ at: { x: e.clientX, y: e.clientY }, photo });
            }}
          >
            <Thumb ipc={ipc} path={full(photo)} />
          </button>
        ))}
      </div>
      {photos && photos.length > shown && (
        <button type="button" className="secondary" onClick={() => setShown(shown + PAGE)}>
          Xem thêm
        </button>
      )}
      {menu && (
        <Menu
          at={menu.at}
          label="Lệnh cho ảnh"
          entries={[
            { label: "Mở", icon: "open", run: () => open(menu.photo) },
            { label: "Mở thư mục chứa", icon: "folder", run: () => onReveal(menu.photo.folder, menu.photo.name) },
          ]}
          onClose={() => setMenu(undefined)}
        />
      )}
    </section>
  );
}
