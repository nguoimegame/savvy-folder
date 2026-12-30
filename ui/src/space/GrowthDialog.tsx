import { t } from "../i18n";
import type { Growth } from "../ipc";
import { formatDate, formatSize } from "../listing/format";
import { Dialog } from "../ops/Dialog";

/** Folders that grew the most since the previous scan. */
export function GrowthDialog({ growth, onGo, onClose }: { growth: Growth; onGo(path: string): void; onClose(): void }) {
  return (
    <Dialog label={t("Chỗ phình ra")} title={t("Lớn lên từ {0}", formatDate(growth.sinceMs))} close={t("Đóng")} actions={null} onClose={onClose}>
      <table aria-label={t("Chỗ phình ra")}>
        <tbody>
          {growth.items.map((item) => (
            <tr key={item.path}>
              <td>
                <button
                  type="button"
                  className="secondary"
                  onClick={() => {
                    onClose();
                    onGo(item.path);
                  }}
                >
                  {item.path}
                </button>
              </td>
              <td>+{formatSize(item.size - item.before)}</td>
              <td className="mute">{formatSize(item.size)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </Dialog>
  );
}
