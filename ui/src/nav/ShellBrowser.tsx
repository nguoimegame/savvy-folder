import { useCallback, useEffect, useState } from "react";
import { Icon } from "../Icon";
import type { Ipc, SfeError, ShellEntry } from "../ipc";
import { useListPage } from "./useListPage";

interface Props {
  ipc: Ipc;
  reload: number;
  /** Mục là thư mục thật trên đĩa thì sang Danh sách. */
  onGo(path: string): void;
  onNewTab(path: string): void;
  onError(message: string): void;
  /** Đang xem một điện thoại hay máy ảnh thay vì Mạng. */
  device?: { name: string; parsing: string };
}

const onDisk = (parsing: string) => /^([a-z]:\\|\\\\[^\\]+\\[^\\]+)/i.test(parsing);

/** Mạng: máy trong mạng, FTP, SFTP. */
export function ShellBrowser({ ipc, reload, onGo, onNewTab, onError, device }: Props) {
  /** Đường đi từ gốc, không tính gốc. */
  const [trail, setTrail] = useState<{ name: string; parsing: string }[]>([]);
  const [items, setItems] = useState<ShellEntry[]>();
  const [message, setMessage] = useState("");
  const [address, setAddress] = useState("");
  const fail = useCallback((e: SfeError) => onError(e.message), [onError]);
  const place = trail.at(-1)?.parsing ?? device?.parsing ?? "network";
  /** Gốc của Mạng chỉ là danh sách máy, không dán vào được. */
  const writable = trail.length > 0 || !!device;
  const label = device?.name ?? "Mạng";
  useEffect(() => {
    let stale = false;
    setItems(undefined);
    list.clear();
    setMessage("");
    ipc.shellList(place).then(
      (found) => !stale && setItems(found),
      (e: SfeError) => !stale && (setItems([]), setMessage(e.message)),
    );
    return () => void (stale = true);
  }, [ipc, place, reload]);

  const entry = (parsing: string) => items?.find((i) => i.parsing === parsing);
  const copy = (parsing: string[]) => void ipc.shellCopyToDownloads(parsing).then((dest) => setMessage(`Đang chép vào ${dest}`), fail);
  const list = useListPage({
    keys: items?.map((i) => i.parsing) ?? [],
    label: `Mục trong ${label}`,
    open: (chosen) => {
      const item = entry(chosen[0]);
      if (item) open(item);
    },
    entries: (chosen) => {
      const one = chosen.length === 1 ? entry(chosen[0]) : undefined;
      return [
        ...(one ? [{ label: "Mở", icon: "open" as const, keys: "Enter", run: () => open(one) }] : []),
        ...(one?.folder && onDisk(one.parsing) ? [{ label: "Mở trong tab mới", icon: "open" as const, run: () => onNewTab(one.parsing) }] : []),
        { label: "Chép vào Tải xuống", icon: "copy", run: () => copy(chosen) },
      ];
    },
  });
  const open = (item: ShellEntry) => {
    // File trên SFTP phải tải về rồi mới mở được.
    if (!item.folder) return /^sftp:/i.test(item.parsing) ? copy([item.parsing]) : void ipc.shellOpen(item.parsing).catch(fail);
    if (onDisk(item.parsing)) return onGo(item.parsing);
    setTrail([...trail, item]);
  };

  return (
    <section className="bin" aria-label={label}>
      <div className="bin-actions">
        <button type="button" className="secondary" disabled={!trail.length} onClick={() => setTrail(trail.slice(0, -1))}>
          Lên một cấp
        </button>
        <button
          type="button"
          className="secondary"
          disabled={!list.chosen.length}
          onClick={() => copy(list.chosen)}
        >
          Chép vào Tải xuống
        </button>
        <button
          type="button"
          className="secondary"
          disabled={!writable || !items}
          onClick={() => {
            setMessage("Đang dán…");
            void ipc.shellPaste(place).then(setMessage, (e: SfeError) => (setMessage(""), fail(e)));
          }}
        >
          Dán vào đây
        </button>
        {!device && (
          <>
        <button type="button" className="secondary" onClick={() => void ipc.mapDrive(true).catch(fail)}>
          Gắn ổ mạng…
        </button>
        <button type="button" className="secondary" onClick={() => void ipc.mapDrive(false).catch(fail)}>
          Ngắt ổ mạng…
        </button>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            const to = address.trim();
            if (/^(s?ftp:\/\/|\\\\)./i.test(to)) setTrail([{ name: to, parsing: to }]);
            else setMessage("Gõ địa chỉ dạng sftp://tên@máy, ftp://máy hoặc \\\\máy");
          }}
        >
          <input aria-label="Địa chỉ FTP, SFTP hoặc máy" placeholder="sftp://, ftp:// hoặc \\máy" value={address} onChange={(e) => setAddress(e.target.value)} />
        </form>
          </>
        )}
        <span role="status">{message || (items ? trail.map((t) => t.name).join(" › ") : "Đang đọc…")}</span>
      </div>
      <table {...list.table}>
        <tbody>
          {items?.map((item) => (
            <tr key={item.parsing} {...list.row(item.parsing)} onDoubleClick={() => open(item)}>
              <td>
                <Icon name={item.folder ? "folder" : "doc"} /> {item.name}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {list.menu}
    </section>
  );
}
