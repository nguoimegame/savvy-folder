import { useEffect, useState } from "react";
import type { Ipc, SfeError, WindowsFound } from "../ipc";
import { formatDate, formatSize } from "../listing/format";
import { useListPage } from "../nav/useListPage";

export interface Deep {
  query: string;
  /** `null`: cả máy. */
  path: string | null;
  /** Chữ trong ảnh hay theo nghĩa; không có thì là bộ tìm kiếm của Windows. */
  kind?: "images" | "meaning" | "labels";
}

/** Kết quả của bộ tìm kiếm Windows: trong nội dung file, theo thuộc tính, hoặc trên cả máy. */
export function DeepSearch({ ipc, deep, onGo, onReveal, onClose, onError }: {
  ipc: Ipc;
  deep: Deep;
  onGo(path: string): void;
  onReveal(folder: string, name: string): void;
  onClose(): void;
  onError(message: string): void;
}) {
  const [found, setFound] = useState<WindowsFound>();
  const [error, setError] = useState("");
  useEffect(() => {
    let stale = false;
    setFound(undefined);
    setError("");
    const search =
      deep.kind === "labels" ? ipc.labelled(deep.path!, deep.query || null) : deep.kind === "images" ? ipc.findInImages(deep.query, deep.path!) : deep.kind === "meaning" ? ipc.meaningSearch(deep.query, deep.path!) : ipc.findWindows(deep.query, deep.path);
    search.then(
      (result) => !stale && setFound(result),
      (e: SfeError) => !stale && setError(e.message),
    );
    return () => void (stale = true);
  }, [ipc, deep]);

  const full = (file: WindowsFound["files"][number]) => `${file.folder.replace(/\\$/, "")}\\${file.name}`;
  const file = (key: string) => found?.files.find((f) => full(f) === key);
  const open = (key: string) => {
    const hit = file(key);
    if (!hit) return;
    if (hit.isFolder) return onGo(key);
    void ipc.openPath(key).catch((e: SfeError) => onError(e.message));
  };
  const list = useListPage({
    keys: found?.files.map(full) ?? [],
    label: "Kết quả của Windows",
    open: (chosen) => open(chosen[0]),
    entries: (chosen) => {
      const one = chosen.length === 1 ? file(chosen[0]) : undefined;
      return [
        ...(one
          ? [
              { label: "Mở", icon: "open" as const, keys: "Enter", run: () => open(chosen[0]) },
              { label: "Mở thư mục chứa", icon: "folder" as const, run: () => onReveal(one.folder, one.name) },
            ]
          : []),
        {
          label: "Chép đường dẫn",
          icon: "copy",
          run: () => void navigator.clipboard.writeText(chosen.map((p) => `"${p}"`).join("\r\n")).catch(() => onError("Không chép được đường dẫn.")),
        },
      ];
    },
  });

  return (
    <div className="bin" aria-label="Kết quả tìm bằng Windows" role="region">
      <div className="bin-actions">
        <button type="button" className="secondary" onClick={onClose}>
          Đóng kết quả này
        </button>
        <span role="status">
          {error ||
            (found
              ? `${found.files.length} mục${found.complete ? "" : " (hết thời gian, có thể còn thiếu)"}`
              : deep.kind === "labels" ? "Đang xem nhãn…" : deep.kind === "images" ? "Đang đọc chữ trong ảnh…" : deep.kind === "meaning" ? "Đang so nghĩa…" : "Đang tìm bằng Windows…")}
        </span>
      </div>
      <table {...list.table}>
        <tbody>
          {found?.files.map((file) => (
            <tr key={full(file)} {...list.row(full(file))} title="Bấm đúp để mở thư mục chứa" onDoubleClick={() => onReveal(file.folder, file.name)}>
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
