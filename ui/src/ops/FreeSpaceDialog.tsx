import { useState } from "react";
import type { Ipc, Junk } from "../ipc";
import { useLoaded } from "../lib/hooks";
import { flipped } from "../lib/sets";
import { formatSize } from "../listing/format";
import { Dialog, Pending } from "./Dialog";

type Kind = Junk | "bin";

/** Tên, giải thích, và có chọn sẵn không. Thứ có thể còn cần thì để người dùng tự chọn. */
const KINDS: Record<Kind, [name: string, about: string, ready: boolean]> = {
  temp: ["File tạm", "Các app để lại, đã quá 7 ngày", true],
  thumbnails: ["Ảnh thu nhỏ", "Windows tự tạo lại khi cần", true],
  shaders: ["Bộ đệm đồ họa DirectX", "Game và app tự tạo lại", true],
  internet: ["File Internet tạm", "Bản lưu của trang web đã xem", true],
  reports: ["Báo cáo lỗi", "Ghi lại lúc app bị hỏng, để tìm nguyên nhân", false],
  bin: ["Thùng rác", "Mọi mục đã xóa của ổ này", false],
};

/** Rác của một ổ đĩa theo từng loại. Không có gì bị xóa cho tới khi bấm nút. */
export function FreeSpaceDialog({ ipc, path, onApply, onSystem, onClose }: { ipc: Ipc; path: string; onApply(kinds: Junk[], bin: boolean): void; onSystem(): void; onClose(): void }) {
  const scan = useLoaded(() => ipc.freeSpaceScan(path), [ipc, path]);
  const found = scan.value;
  const [changed, setChanged] = useState(new Set<Kind>());
  const items = found ? [...found.junk, { kind: "bin" as const, bytes: found.bin }].filter((i) => i.bytes > 0) : [];
  const picked = items.filter((i) => KINDS[i.kind][2] !== changed.has(i.kind));
  const total = picked.reduce((sum, i) => sum + i.bytes, 0);
  return (
    <Dialog
      label="Giải phóng dung lượng"
      title={`Giải phóng dung lượng ổ ${path.replace(/\\$/, "")}`}
      onClose={onClose}
      actions={
        <>
          {found?.system && (
            <button type="button" className="secondary" title="Mở Disk Cleanup của Windows, cần quyền quản trị" onClick={onSystem}>
              Dọn file hệ thống…
            </button>
          )}
          <button
            type="button"
            className="primary"
            disabled={!picked.length}
            onClick={() => onApply(picked.flatMap((i) => (i.kind === "bin" ? [] : [i.kind])), picked.some((i) => i.kind === "bin"))}
          >
            Xóa vĩnh viễn {picked.length > 0 && `(${formatSize(total)})`}
          </button>
        </>
      }
    >
      <Pending of={scan} text="Đang tìm rác trên ổ…" />
      {found && !items.length && <p className="mute">Không thấy gì cần dọn.</p>}
      {!!items.length && (
        <>
          <p className="mute">Các mục đã chọn bị xóa hẳn, không qua Thùng rác và không hoàn tác được.</p>
          <table aria-label="Rác trên ổ">
            <tbody>
              {items.map(({ kind, bytes }) => (
                <tr key={kind}>
                  <td>
                    <label className="check">
                      <input type="checkbox" checked={picked.some((i) => i.kind === kind)} onChange={() => setChanged(flipped(changed, kind))} />
                      {KINDS[kind][0]}
                    </label>
                  </td>
                  <td className="mute">{KINDS[kind][1]}</td>
                  <td>{formatSize(bytes)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </>
      )}
    </Dialog>
  );
}
