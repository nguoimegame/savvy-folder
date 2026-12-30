import { msg, t } from "../i18n";
import type { IconName } from "../Icon";
import type { ExtTotal, Ipc } from "../ipc";
import { useLoaded } from "../lib/hooks";
import { formatCount, formatSize } from "../listing/format";
import { extsOf, iconOf } from "../listing/kinds";
import { Dialog, Pending } from "../ops/Dialog";

const NAMES: Partial<Record<IconName, string>> = {
  image: msg("Ảnh"),
  video: msg("Video"),
  audio: msg("Âm thanh"),
  archive: msg("File nén"),
  doc: msg("Tài liệu"),
  sheet: msg("Bảng tính"),
  app: msg("Chương trình và lối tắt"),
  code: msg("Mã nguồn"),
};
const SHOWN_EXTS = 4;

export interface TypeTotal {
  type: IconName;
  size: number;
  files: number;
  /** Extensions taking the most space, largest first. */
  exts: string[];
}

/** Groups extensions into file types, largest first. `totals` must already be largest first. */
export function byType(totals: ExtTotal[]): TypeTotal[] {
  const types = new Map<IconName, TypeTotal>();
  for (const { ext, size, files } of totals) {
    const type = iconOf({ kind: "file", ext });
    const total = types.get(type) ?? { type, size: 0, files: 0, exts: [] };
    types.set(type, total);
    total.size += size;
    total.files += files;
    if (ext && size && total.exts.length < SHOWN_EXTS) total.exts.push(ext);
  }
  return [...types.values()].sort((a, b) => b.size - a.size);
}

/** Space map filter matching one type; files of no known type are whatever the others leave. */
export const filterOf = (type: IconName): string =>
  NAMES[type]
    ? extsOf(type).map((ext) => `*.${ext}`).join(";")
    : (Object.keys(NAMES) as IconName[]).flatMap(extsOf).map((ext) => `|*.${ext}`).join(";");

/** Space per file type beneath the viewed folder. Clicking one filters the map. */
export function TypesDialog({ ipc, session, id, onFilter, onClose }: { ipc: Ipc; session: number; id: number; onFilter(filter: string): void; onClose(): void }) {
  const load = useLoaded(() => ipc.spaceTypes(session, id), [ipc, session, id]);
  const types = load.value && byType(load.value);
  const whole = types?.reduce((sum, type) => sum + type.size, 0) || 1;
  return (
    <Dialog label={t("Dung lượng theo loại file")} close={t("Đóng")} actions={null} onClose={onClose}>
      <Pending of={load} text={t("Đang đọc…")} />
      {types && !types.length && <p className="mute">{t("Thư mục này không chiếm dung lượng")}</p>}
      {!!types?.length && (
        <>
          <p className="mute">{t("Bấm một loại để chỉ hiện loại đó trên bản đồ.")}</p>
          <table aria-label={t("Dung lượng theo loại file")} className="types">
            <tbody>
              {types.map(({ type, size, files, exts }) => (
                <tr key={type}>
                  <td>
                    <button
                      type="button"
                      className="secondary"
                      onClick={() => {
                        onClose();
                        onFilter(filterOf(type));
                      }}
                    >
                      {t(NAMES[type] ?? msg("Loại khác"))}
                    </button>
                  </td>
                  <td>{formatSize(size)}</td>
                  <td>
                    <div className="meter">
                      <span style={{ width: `${(size / whole) * 100}%` }} />
                    </div>
                  </td>
                  <td className="mute">{t("{0} file", formatCount(files))}</td>
                  <td className="mute">{exts.join(", ")}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </>
      )}
    </Dialog>
  );
}
