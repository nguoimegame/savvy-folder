import { useEffect, useState } from "react";
import type { Ipc } from "../ipc";
import { useLoaded } from "../lib/hooks";
import { flipped } from "../lib/sets";
import { formatSize } from "../listing/format";
import { Dialog, Pending } from "./Dialog";

/** Duyệt file trùng theo nhóm. Bản đầu của mỗi nhóm không được chọn sẵn. */
export function DuplicatesDialog({ ipc, path, onApply, onClose }: { ipc: Ipc; path: string; onApply(chosen: [number, number][]): void; onClose(): void }) {
  const search = useLoaded(() => ipc.findDuplicates(path), [ipc, path]);
  const found = search.value;
  const [picked, setPicked] = useState(new Set<string>());
  useEffect(() => setPicked(new Set(found?.groups.flatMap((g, i) => g.files.slice(1).map((_, j) => `${i}:${j + 1}`)))), [found]);
  const wasted = found?.groups.reduce((sum, g, i) => sum + g.size * g.files.filter((_, j) => picked.has(`${i}:${j}`)).length, 0) ?? 0;
  return (
    <Dialog
      label="File trùng"
      title="File trùng trong thư mục này"
      onClose={onClose}
      actions={
        <button
          type="button"
          className="primary"
          disabled={!picked.size}
          onClick={() => onApply([...picked].map((key) => key.split(":").map(Number) as [number, number]))}
        >
          Vào Thùng rác {picked.size > 0 && `${picked.size} file (${formatSize(wasted)})`}
        </button>
      }
    >
      <Pending of={search} text="Đang so nội dung…" />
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
                  <input type="checkbox" checked={picked.has(`${i}:${j}`)} onChange={() => setPicked(flipped(picked, `${i}:${j}`))} />
                  {file}
                </label>
              ))}
            </fieldset>
          ))}
        </div>
      )}
    </Dialog>
  );
}
