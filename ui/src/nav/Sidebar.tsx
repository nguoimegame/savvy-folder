import { useEffect, useState } from "react";
import { Icon, type IconName } from "../Icon";
import type { Folder, Ipc, Places } from "../ipc";
import { formatSize } from "../listing/format";
import { samePath } from "./path";

const ICONS: Record<Folder["kind"], IconName> = { downloads: "folder", documents: "doc", desktop: "app", pictures: "image", home: "home" };

/** Ổ dùng từ chừng này trở lên thì báo bằng màu. */
const NEARLY_FULL = 0.9;

export function Sidebar({ ipc, path, onGo }: { ipc: Ipc; path: string; onGo(path: string): void }) {
  const [places, setPlaces] = useState<Places>({ folders: [], drives: [] });

  useEffect(() => {
    // Đọc lại khi quay về cửa sổ: USB vừa cắm, dung lượng vừa đổi.
    const load = () => void ipc.places().then(setPlaces, () => {});
    load();
    window.addEventListener("focus", load);
    return () => window.removeEventListener("focus", load);
  }, [ipc]);

  const current = (at: string) => (samePath(at, path) ? ("page" as const) : undefined);
  return (
    <nav className="side" aria-label="Vị trí">
      {places.folders.map((f) => (
        <button key={f.path} type="button" className="place" aria-current={current(f.path)} onClick={() => onGo(f.path)}>
          <Icon name={ICONS[f.kind] ?? "folder"} />
          <span>{f.name}</span>
        </button>
      ))}
      {places.drives.length > 0 && <h2>Ổ đĩa</h2>}
      {places.drives.map((d) => {
        const used = d.free !== null && d.total ? 1 - d.free / d.total : undefined;
        return (
          <button key={d.path} type="button" className="place drive" aria-current={current(d.path)} onClick={() => onGo(d.path)}>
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
    </nav>
  );
}
