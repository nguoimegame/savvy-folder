import { useCallback, useEffect, useState } from "react";
import { Icon } from "../Icon";
import type { Ipc, SfeError, ShellEntry } from "../ipc";
import { useListPage } from "./useListPage";

interface Props {
  ipc: Ipc;
  root: "computer" | "network" | "libraries";
  reload: number;
  /** Mục là thư mục thật trên đĩa thì sang Danh sách. */
  onGo(path: string): void;
  onNewTab(path: string): void;
  onError(message: string): void;
}

const onDisk = (parsing: string) => /^([a-z]:\\|\\\\[^\\]+\\[^\\]+)/i.test(parsing) && !/\.library-ms$/i.test(parsing);
const ROOTS = { computer: "Máy này", network: "Mạng", libraries: "Thư viện" };

/** Máy này và Mạng: điện thoại, máy ảnh, máy trong mạng, FTP. */
export function ShellBrowser({ ipc, root, reload, onGo, onNewTab, onError }: Props) {
  /** Đường đi từ gốc, không tính gốc. */
  const [trail, setTrail] = useState<{ name: string; parsing: string }[]>([]);
  const [items, setItems] = useState<ShellEntry[]>();
  const [message, setMessage] = useState("");
  const [address, setAddress] = useState("");
  const fail = useCallback((e: SfeError) => onError(e.message), [onError]);
  const place = trail.at(-1)?.parsing ?? (root === "libraries" ? "shell:Libraries" : root);
  useEffect(() => setTrail([]), [root]);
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
    label: `Mục trong ${ROOTS[root]}`,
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
    if (!item.folder) return void ipc.shellOpen(item.parsing).catch(fail);
    if (onDisk(item.parsing)) return onGo(item.parsing);
    setTrail([...trail, item]);
  };

  return (
    <section className="bin" aria-label={ROOTS[root]}>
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
        {root === "network" && (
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
                if (/^(ftp:\/\/|\\\\)./i.test(to)) setTrail([{ name: to, parsing: to }]);
                else setMessage("Gõ địa chỉ dạng ftp://máy hoặc \\\\máy");
              }}
            >
              <input aria-label="Địa chỉ FTP hoặc máy" placeholder="ftp://máy hoặc \\máy" value={address} onChange={(e) => setAddress(e.target.value)} />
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
