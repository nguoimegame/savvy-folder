import { useState } from "react";
import { t, tm } from "../i18n";
import type { Ipc, SfeError } from "../ipc";
import { useLoaded } from "../lib/hooks";
import { flipped } from "../lib/sets";
import { formatSize } from "../listing/format";
import { Dialog, Pending } from "./Dialog";

/** Background apps to put to sleep, and apps that start with Windows. Changes apply at once. */
export function PerformanceDialog({ ipc, onClose }: { ipc: Ipc; onClose(): void }) {
  const look = useLoaded(() => ipc.performanceLook(), [ipc]);
  /** Rows switched since loading, by exe or startup id. */
  const [changed, setChanged] = useState(new Set<string>());
  const [problem, setProblem] = useState("");
  const flip = (key: string, saved: Promise<void>) => {
    setProblem("");
    setChanged((now) => flipped(now, key));
    saved.catch((e: SfeError) => {
      setProblem(e.message);
      setChanged((now) => flipped(now, key));
    });
  };
  const found = look.value;
  return (
    <Dialog label={t("Tối ưu hiệu năng")} close={t("Đóng")} actions={null} onClose={onClose}>
      {problem && <p role="alert">{tm(problem)}</p>}
      <Pending of={look} text={t("Đang đo các ứng dụng đang chạy…")} />
      {found && (
        <div className="groups">
          <fieldset>
            <legend>{t("Cho ngủ khi chạy nền")}</legend>
            <p className="mute">{t("Khi bạn không dùng tới, ứng dụng được chọn chạy ở chế độ tiết kiệm của Windows. Nó trở lại bình thường khi bạn mở lại, hoặc khi SavvyFolder đóng.")}</p>
            {!found.apps.length && <p className="mute">{t("Không thấy ứng dụng nào.")}</p>}
            <table aria-label={t("Cho ngủ khi chạy nền")} className="sizes">
              <tbody>
                {found.apps.map((app) => {
                  const on = app.sleeping !== changed.has(app.exe);
                  return (
                    <tr key={app.exe} title={app.exe}>
                      <td>
                        <label className="check">
                          <input type="checkbox" checked={on} onChange={() => flip(app.exe, ipc.setAppSleeping(app.exe, !on))} />
                          {app.name}
                        </label>
                      </td>
                      <td>{app.bytes ? formatSize(app.bytes) : <span className="mute">{t("Không chạy")}</span>}</td>
                      <td className="mute">{app.bytes > 0 && `CPU ${Math.round(app.cpu)}%`}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </fieldset>
          <fieldset>
            <legend>{t("Khởi động cùng Windows")}</legend>
            <p className="mute">{t("Bỏ chọn để máy khởi động nhẹ hơn. Ứng dụng vẫn còn và vẫn mở được như thường.")}</p>
            {!found.startup.length && <p className="mute">{t("Không thấy ứng dụng nào.")}</p>}
            <table aria-label={t("Khởi động cùng Windows")}>
              <tbody>
                {found.startup.map((app) => {
                  const on = app.enabled !== changed.has(app.id);
                  return (
                    <tr key={app.id} title={app.command}>
                      <td>
                        <label className="check">
                          <input type="checkbox" checked={on} disabled={app.locked} onChange={() => flip(app.id, ipc.setStartupApp(app.id, !on))} />
                          {app.name}
                        </label>
                      </td>
                      <td className="mute">{app.locked && t("Cần quyền quản trị, đổi trong Task Manager")}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </fieldset>
        </div>
      )}
    </Dialog>
  );
}
