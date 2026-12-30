import { useEffect, useState } from "react";
import { t } from "../i18n";
import { Icon } from "../Icon";
import type { HomeFile, HomeFiles, Ipc, Places, SfeError } from "../ipc";
import { type Entry, Menu, type Point } from "../menu/Menu";
import { samePath } from "../nav/path";

interface Props {
  ipc: Ipc;
  /** Reload when this changes. */
  reload: number;
  pins: number;
  onGo(path: string): void;
  onNewTab(path: string): void;
  onReveal(folder: string, name: string): void;
  onError(message: string): void;
}

/** Starting view: frequent folders, Favorites, and recently opened files. */
export function Home({ ipc, reload, pins, onGo, onNewTab, onReveal, onError }: Props) {
  const [places, setPlaces] = useState<Places>();
  const [files, setFiles] = useState<HomeFiles>();
  const [menu, setMenu] = useState<{ at: Point; file: HomeFile }>();
  const [changed, setChanged] = useState(0);
  const failed = (e: SfeError) => onError(e.message);

  useEffect(() => {
    let closed = false;
    const load = () => {
      ipc.places().then((p) => !closed && setPlaces(p), failed);
      ipc.home().then((f) => !closed && setFiles(f), failed);
    };
    load();
    // Returning after opening a file in another app: the Recent list has changed.
    window.addEventListener("focus", load);
    return () => {
      closed = true;
      window.removeEventListener("focus", load);
    };
  }, [ipc, reload, pins, changed]);

  const open = (file: HomeFile) => void ipc.openPath(file.path).catch(failed);
  const entries = (file: HomeFile): Entry[] => {
    const liked = files?.favorites.some((f) => samePath(f.path, file.path));
    const change = () => (liked ? ipc.unfavorite(file.path) : ipc.favorite(file.path)).then(() => setChanged((n) => n + 1), failed);
    return [
      { label: t("Mở"), icon: "open", keys: "Enter", run: () => open(file) },
      { label: t("Mở thư mục chứa"), icon: "folder", run: () => onReveal(file.folder, file.name) },
      { label: t(liked ? "Bỏ khỏi Yêu thích" : "Thêm vào Yêu thích"), icon: "home", run: () => void change() },
    ];
  };
  const list = (items: HomeFile[], empty: string) =>
    items.length ? (
      <div className="files">
        {items.map((file) => (
          <button
            key={file.path}
            type="button"
            title={file.path}
            onDoubleClick={() => open(file)}
            // `detail` is 0 for keyboard activation.
            onClick={(e) => e.detail === 0 && open(file)}
            onContextMenu={(e) => {
              e.preventDefault();
              setMenu({ at: { x: e.clientX, y: e.clientY }, file });
            }}
          >
            <Icon name="file" />
            <span>{file.name}</span>
            <small>{file.folder}</small>
          </button>
        ))}
      </div>
    ) : (
      <p>{empty}</p>
    );

  return (
    <div className="home">
      <h3>{t("Thường dùng")}</h3>
      <div className="tiles">
        {places &&
          [
            ...places.folders.map((f) => ({ ...f, label: t(f.name) })),
            ...places.pinned.map((f) => ({ ...f, label: f.name })),
          ].map((f) => (
            <button
              key={f.path}
              type="button"
              title={f.path}
              onClick={() => onGo(f.path)}
              onMouseDown={(e) => e.button === 1 && e.preventDefault()}
              onAuxClick={(e) => e.button === 1 && onNewTab(f.path)}
            >
              <Icon name="folder" />
              {f.label}
            </button>
          ))}
      </div>
      <h3>{t("Yêu thích")}</h3>
      {files && list(files.favorites, t("Chưa có. Bấm phải vào một file rồi chọn “Thêm vào Yêu thích”."))}
      <h3>{t("Gần đây")}</h3>
      {files && list(files.recent, t("Chưa có file nào mở gần đây."))}
      {menu && <Menu at={menu.at} label={t("Lệnh cho {0}", menu.file.name)} entries={entries(menu.file)} onClose={() => setMenu(undefined)} />}
    </div>
  );
}
