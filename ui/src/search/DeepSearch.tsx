import { useEffect, useState } from "react";
import type { Ipc, SfeError, WindowsFound } from "../ipc";
import { formatDate, formatSize } from "../listing/format";

export interface Deep {
  query: string;
  /** `null`: cả máy. */
  path: string | null;
}

/** Kết quả của bộ tìm kiếm Windows: trong nội dung file, theo thuộc tính, hoặc trên cả máy. */
export function DeepSearch({ ipc, deep, onReveal, onClose }: { ipc: Ipc; deep: Deep; onReveal(folder: string, name: string): void; onClose(): void }) {
  const [found, setFound] = useState<WindowsFound>();
  const [error, setError] = useState("");
  useEffect(() => {
    let stale = false;
    setFound(undefined);
    setError("");
    ipc.findWindows(deep.query, deep.path).then(
      (result) => !stale && setFound(result),
      (e: SfeError) => !stale && setError(e.message),
    );
    return () => void (stale = true);
  }, [ipc, deep]);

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
              : "Đang tìm bằng Windows…")}
        </span>
      </div>
      <table>
        <tbody>
          {found?.files.map((file) => (
            <tr key={`${file.folder}\\${file.name}`} title="Bấm đúp để mở thư mục chứa" onDoubleClick={() => onReveal(file.folder, file.name)}>
              <td>{file.name}</td>
              <td title={file.folder}>{file.folder}</td>
              <td>{formatDate(file.modifiedMs)}</td>
              <td>{file.isFolder ? "" : formatSize(file.size)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
