import { useEffect, useState } from "react";
import { t, tm } from "../i18n";
import type { InstalledApp, Ipc, SfeError } from "../ipc";
import { useWindowEvent } from "../lib/hooks";
import { formatSize } from "../listing/format";
import { Dialog } from "./Dialog";

/** Installed apps, largest first. Each button opens that app's own uninstaller. */
export function AppsDialog({ ipc, onClose }: { ipc: Ipc; onClose(): void }) {
  const [apps, setApps] = useState<InstalledApp[]>();
  const [problem, setProblem] = useState("");
  const [find, setFind] = useState("");
  const failed = (e: SfeError) => setProblem(e.message);
  const load = () => void ipc.installedApps().then(setApps, failed);
  useEffect(load, [ipc]);
  // Coming back from an uninstaller: the app may be gone. Keep the old list on screen meanwhile.
  useWindowEvent("focus", load);
  const wanted = find.trim().toLowerCase();
  const shown = apps?.filter((app) => `${app.name} ${app.publisher}`.toLowerCase().includes(wanted));
  return (
    <Dialog label={t("Gỡ ứng dụng")} close={t("Đóng")} actions={null} onClose={onClose}>
      <p className="mute">{t("Trình gỡ của chính ứng dụng sẽ mở ra. Dung lượng do ứng dụng tự khai hoặc đo từ thư mục cài. Ứng dụng từ Microsoft Store gỡ trong Cài đặt của Windows.")}</p>
      {problem && <p role="alert">{tm(problem)}</p>}
      {!apps && !problem && <p className="mute">{t("Đang đọc…")}</p>}
      {apps && <input type="search" aria-label={t("Tìm ứng dụng")} placeholder={t("Tìm ứng dụng")} value={find} onChange={(e) => setFind(e.target.value)} />}
      {shown && !shown.length && <p className="mute">{t("Không thấy ứng dụng nào.")}</p>}
      {!!shown?.length && (
        <table aria-label={t("Gỡ ứng dụng")} className="sizes">
          <tbody>
            {shown.map((app) => (
              <tr key={app.id}>
                <td>
                  {app.name} <small className="mute">{[app.publisher, app.version].filter(Boolean).join(", ")}</small>
                </td>
                <td>{app.size === null ? "" : formatSize(app.size)}</td>
                <td>
                  <button
                    type="button"
                    className="secondary"
                    aria-label={t("Gỡ {0}", app.name)}
                    onClick={() => {
                      setProblem("");
                      ipc.uninstallApp(app.id).catch(failed);
                    }}
                  >
                    {t("Gỡ…")}
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </Dialog>
  );
}
