import { msg, t, tm } from "../i18n";
import type { Ipc, SfeError, WindowsFound } from "../ipc";
import { copyPathText } from "../lib/clipboard";
import { useLoaded } from "../lib/hooks";
import { formatDate, formatSize } from "../listing/format";
import { joinPath } from "../nav/path";
import { useListPage } from "../nav/useListPage";

export interface Deep {
  query: string;
  /** `null`: cả máy. */
  path: string | null;
  /** Không có thì là bộ tìm kiếm của Windows. */
  kind?: Kind;
}

type Kind = "windows" | "images" | "meaning" | "labels";

/** Mỗi cách tìm một dòng: chữ hiện lúc chờ, và lệnh của Rust. */
const KINDS: Record<Kind, { waiting: string; find(ipc: Ipc, deep: Deep): Promise<WindowsFound> }> = {
  windows: { waiting: msg("Đang tìm bằng Windows…"), find: (ipc, { query, path }) => ipc.findWindows(query, path) },
  images: { waiting: msg("Đang đọc chữ trong ảnh…"), find: (ipc, { query, path }) => ipc.findInImages(query, path!) },
  meaning: { waiting: msg("Đang so nghĩa…"), find: (ipc, { query, path }) => ipc.meaningSearch(query, path!) },
  labels: { waiting: msg("Đang xem nhãn…"), find: (ipc, { query, path }) => ipc.labelled(path!, query || null) },
};

/** Kết quả của bộ tìm kiếm Windows: trong nội dung file, theo thuộc tính, hoặc trên cả máy. */
export function DeepSearch({ ipc, deep, onGo, onReveal, onClose, onError }: {
  ipc: Ipc;
  deep: Deep;
  onGo(path: string): void;
  onReveal(folder: string, name: string): void;
  onClose(): void;
  onError(message: string): void;
}) {
  const kind = KINDS[deep.kind ?? "windows"];
  const { value: found, error } = useLoaded(() => kind.find(ipc, deep), [ipc, deep]);

  const full = (file: WindowsFound["files"][number]) => joinPath(file.folder, file.name);
  const file = (key: string) => found?.files.find((f) => full(f) === key);
  const open = (key: string) => {
    const hit = file(key);
    if (!hit) return;
    if (hit.isFolder) return onGo(key);
    void ipc.openPath(key).catch((e: SfeError) => onError(e.message));
  };
  const list = useListPage({
    keys: found?.files.map(full) ?? [],
    label: t("Kết quả của Windows"),
    open: (chosen) => open(chosen[0]),
    entries: (chosen) => {
      const one = chosen.length === 1 ? file(chosen[0]) : undefined;
      return [
        ...(one
          ? [
              { label: t("Mở"), icon: "open" as const, keys: "Enter", run: () => open(chosen[0]) },
              { label: t("Mở thư mục chứa"), icon: "folder" as const, run: () => onReveal(one.folder, one.name) },
            ]
          : []),
        {
          label: t("Chép đường dẫn"),
          icon: "copy",
          run: () => void copyPathText(chosen).catch(() => onError(t("Không chép được đường dẫn."))),
        },
      ];
    },
  });

  return (
    <div className="bin" aria-label={t("Kết quả tìm bằng Windows")} role="region">
      <div className="bin-actions">
        <button type="button" className="secondary" onClick={onClose}>
          {t("Đóng kết quả này")}
        </button>
        <span role="status">
          {error
            ? tm(error)
            : found
              ? found.complete
                ? t("{0} mục", found.files.length)
                : t("{0} mục (hết thời gian, có thể còn thiếu)", found.files.length)
              : t(kind.waiting)}
        </span>
      </div>
      <table {...list.table}>
        <tbody>
          {found?.files.map((file) => (
            <tr key={full(file)} {...list.row(full(file))} title={t("Bấm đúp để mở thư mục chứa")} onDoubleClick={() => onReveal(file.folder, file.name)}>
              <td>{file.name}</td>
              <td title={file.folder}>{file.folder}</td>
              <td>{formatDate(file.modifiedMs)}</td>
              <td>{file.isFolder ? "" : formatSize(file.size)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {list.menu}
    </div>
  );
}
