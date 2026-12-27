import { useEffect, useState, type MouseEvent } from "react";
import { Icon, type IconName } from "../Icon";
import type { Folder, Ipc, Places, SfeError } from "../ipc";
import { formatSize } from "../listing/format";
import { type Entry, Menu, type Point } from "../menu/Menu";
import { samePath } from "./path";

const ICONS: Record<Folder["kind"], IconName> = { downloads: "folder", documents: "doc", desktop: "app", pictures: "image", home: "home" };

/** Ổ dùng từ chừng này trở lên thì báo bằng màu. */
const NEARLY_FULL = 0.9;

interface Props {
  ipc: Ipc;
  path: string;
  /** Đổi thì đọc lại danh sách ghim. */
  pins: number;
  onGo(path: string): void;
  onNewTab(path: string): void;
  onNewWindow(path: string): void;
  onPinned(): void;
  onError(message: string): void;
}

export function Sidebar({ ipc, path, pins, onGo, onNewTab, onNewWindow, onPinned, onError }: Props) {
  const [places, setPlaces] = useState<Places>({ folders: [], pinned: [], drives: [] });
  const [menu, setMenu] = useState<{ at: Point; path: string; pinned: boolean }>();

  useEffect(() => {
    // Đọc lại khi quay về cửa sổ: USB vừa cắm, dung lượng vừa đổi, cửa sổ khác vừa ghim.
    const load = () => void ipc.places().then(setPlaces, () => {});
    load();
    window.addEventListener("focus", load);
    return () => window.removeEventListener("focus", load);
  }, [ipc, pins]);

  /** Phần chung của mọi mục: mở, mở bằng nút giữa, menu. */
  const place = (at: string, pinned = false) => ({
    type: "button" as const,
    "aria-current": samePath(at, path) ? ("page" as const) : undefined,
    onClick: () => onGo(at),
    onMouseDown: (e: MouseEvent) => e.button === 1 && e.preventDefault(),
    onAuxClick: (e: MouseEvent) => e.button === 1 && onNewTab(at),
    onContextMenu: (e: MouseEvent) => {
      e.preventDefault();
      setMenu({ at: { x: e.clientX, y: e.clientY }, path: at, pinned });
    },
  });
  const entries = ({ path: at, pinned }: { path: string; pinned: boolean }): Entry[] => [
    { label: "Mở trong tab mới", icon: "open", run: () => onNewTab(at) },
    { label: "Mở trong cửa sổ mới", icon: "apps", run: () => onNewWindow(at) },
    ...(pinned
      ? (["-", { label: "Bỏ ghim", icon: "trash", run: () => void ipc.unpin(at).then(onPinned, (e: SfeError) => onError(e.message)) }] as Entry[])
      : []),
  ];

  return (
    <nav className="side" aria-label="Vị trí">
      {places.folders.map((f) => (
        <button key={f.path} className="place" {...place(f.path)}>
          <Icon name={ICONS[f.kind] ?? "folder"} />
          <span>{f.name}</span>
        </button>
      ))}
      {places.pinned.length > 0 && <h2>Đã ghim</h2>}
      {places.pinned.map((p) => (
        <button key={p.path} className="place" title={p.path} {...place(p.path, true)}>
          <Icon name="folder" />
          <span>{p.name}</span>
        </button>
      ))}
      {places.drives.length > 0 && <h2>Ổ đĩa</h2>}
      {places.drives.map((d) => {
        const used = d.free !== null && d.total ? 1 - d.free / d.total : undefined;
        return (
          <button key={d.path} className="place drive" {...place(d.path)}>
            <Icon name="drive" />
            <span>
              <span className="drive-name">
                {d.path.replace(/\\$/, "")}
                {d.free !== null && <small>{formatSize(d.free)} trống</small>}
              </span>
              {used !== undefined && (
                <span className={used >= NEARLY_FULL ? "meter full" : "meter"} aria-hidden="true">
                  <span style={{ width: `${Math.round(used * 100)}%` }} />
                </span>
              )}
            </span>
          </button>
        );
      })}
      {menu && <Menu at={menu.at} label="Lệnh cho mục ở cột trái" entries={entries(menu)} onClose={() => setMenu(undefined)} />}
    </nav>
  );
}
