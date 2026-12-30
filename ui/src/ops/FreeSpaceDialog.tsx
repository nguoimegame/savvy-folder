import { useState } from "react";
import { msg, t } from "../i18n";
import type { Ipc, Junk } from "../ipc";
import { useLoaded } from "../lib/hooks";
import { flipped } from "../lib/sets";
import { formatSize } from "../listing/format";
import { Dialog, Pending } from "./Dialog";

type Kind = Junk | "bin";

/** Name, description, and whether preselected. Items that might still be needed are left unchecked. */
const KINDS: Record<Kind, [name: string, about: string, ready: boolean]> = {
  temp: [msg("File tạm"), msg("Các app để lại, đã quá 7 ngày"), true],
  thumbnails: [msg("Ảnh thu nhỏ"), msg("Windows tự tạo lại khi cần"), true],
  shaders: [msg("Bộ đệm đồ họa DirectX"), msg("Game và app tự tạo lại"), true],
  internet: [msg("File Internet tạm"), msg("Bản lưu của trang web đã xem"), true],
  chrome: [msg("Bộ đệm Chrome"), msg("Tự tạo lại, không mất đăng nhập hay lịch sử"), true],
  edge: [msg("Bộ đệm Edge"), msg("Tự tạo lại, không mất đăng nhập hay lịch sử"), true],
  firefox: [msg("Bộ đệm Firefox"), msg("Tự tạo lại, không mất đăng nhập hay lịch sử"), true],
  reports: [msg("Báo cáo lỗi"), msg("Ghi lại lúc app bị hỏng, để tìm nguyên nhân"), false],
  bin: [msg("Thùng rác"), msg("Mọi mục đã xóa của ổ này"), false],
};

/** Drive junk grouped by category. Nothing is deleted until the button is clicked. */
export function FreeSpaceDialog({ ipc, path, onApply, onSystem, onClose }: { ipc: Ipc; path: string; onApply(kinds: Junk[], bin: boolean): void; onSystem(): void; onClose(): void }) {
  const scan = useLoaded(() => ipc.freeSpaceScan(path), [ipc, path]);
  const found = scan.value;
  const [changed, setChanged] = useState(new Set<Kind>());
  const items = found ? [...found.junk, { kind: "bin" as const, bytes: found.bin, running: false }].filter((i) => i.bytes > 0) : [];
  const picked = items.filter((i) => (KINDS[i.kind][2] && !i.running) !== changed.has(i.kind));
  const total = picked.reduce((sum, i) => sum + i.bytes, 0);
  return (
    <Dialog
      label={t("Giải phóng dung lượng")}
      title={t("Giải phóng dung lượng ổ {0}", path.replace(/\\$/, ""))}
      onClose={onClose}
      actions={
        <>
          {found?.system && (
            <button type="button" className="secondary" title={t("Mở Disk Cleanup của Windows, cần quyền quản trị")} onClick={onSystem}>
              {t("Dọn file hệ thống…")}
            </button>
          )}
          <button
            type="button"
            className="primary"
            disabled={!picked.length}
            onClick={() => onApply(picked.flatMap((i) => (i.kind === "bin" ? [] : [i.kind])), picked.some((i) => i.kind === "bin"))}
          >
            {picked.length > 0 ? t("Xóa vĩnh viễn ({0})", formatSize(total)) : t("Xóa vĩnh viễn")}
          </button>
        </>
      }
    >
      <Pending of={scan} text={t("Đang tìm rác trên ổ…")} />
      {found && !items.length && <p className="mute">{t("Không thấy gì cần dọn.")}</p>}
      {!!items.length && (
        <>
          <p className="mute">{t("Các mục đã chọn bị xóa hẳn, không qua Thùng rác và không hoàn tác được.")}</p>
          <table aria-label={t("Rác trên ổ")}>
            <tbody>
              {items.map(({ kind, bytes, running }) => (
                <tr key={kind}>
                  <td>
                    <label className="check">
                      <input type="checkbox" checked={picked.some((i) => i.kind === kind)} onChange={() => setChanged(flipped(changed, kind))} />
                      {t(KINDS[kind][0])}
                    </label>
                  </td>
                  <td className="mute">{running ? t("Đang mở, nên đóng trước khi dọn") : t(KINDS[kind][1])}</td>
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
