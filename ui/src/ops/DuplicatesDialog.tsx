import { useEffect, useState } from "react";
import type { DuplicateFound, Ipc, SfeError } from "../ipc";
import { formatSize } from "../listing/format";

/** Duyệt file trùng theo nhóm. Bản đầu của mỗi nhóm không được chọn sẵn. */
export function DuplicatesDialog({ ipc, path, onApply, onClose }: { ipc: Ipc; path: string; onApply(chosen: [number, number][]): void; onClose(): void }) {
  const [found, setFound] = useState<DuplicateFound>();
  const [picked, setPicked] = useState(new Set<string>());
  const [error, setError] = useState("");
  useEffect(() => {
    ipc.findDuplicates(path).then(
      (result) => {
        setFound(result);
        setPicked(new Set(result.groups.flatMap((g, i) => g.files.slice(1).map((_, j) => `${i}:${j + 1}`))));
      },
      (e: SfeError) => setError(e.message),
    );
  }, [ipc, path]);
  const toggle = (key: string) =>
    setPicked((old) => {
      const next = new Set(old);
      if (!next.delete(key)) next.add(key);
      return next;
    });
  const wasted = found?.groups.reduce((sum, g, i) => sum + g.size * g.files.filter((_, j) => picked.has(`${i}:${j}`)).length, 0) ?? 0;
  return (
    <div className="confirm rename-many">
      <div role="dialog" aria-label="File trùng" tabIndex={-1} onKeyDown={(e) => e.key === "Escape" && onClose()}>
        <h2>File trùng trong thư mục này</h2>
        {!found && !error && <p className="mute">Đang so nội dung…</p>}
        {error && <p role="alert">{error}</p>}
        {found && !found.groups.length && <p className="mute">Không thấy file nào trùng nhau.</p>}
        {found && !found.complete && <p className="mute">Thư mục quá lớn, mới xét được một phần.</p>}
        {!!found?.groups.length && (
          <div className="groups">
            {found.groups.map((group, i) => (
              <fieldset key={i}>
                <legend>
                  {group.files.length} bản, mỗi bản {formatSize(group.size)}
                </legend>
                {group.files.map((file, j) => (
                  <label key={file} className="check">
                    <input type="checkbox" checked={picked.has(`${i}:${j}`)} onChange={() => toggle(`${i}:${j}`)} />
                    {file}
                  </label>
                ))}
              </fieldset>
            ))}
          </div>
        )}
        <div className="confirm-actions">
          <button type="button" className="secondary" autoFocus onClick={onClose}>
            Hủy
          </button>
          <button
            type="button"
            className="primary"
            disabled={!picked.size}
            onClick={() => onApply([...picked].map((key) => key.split(":").map(Number) as [number, number]))}
          >
            Vào Thùng rác {picked.size > 0 && `${picked.size} file (${formatSize(wasted)})`}
          </button>
        </div>
      </div>
    </div>
  );
}
