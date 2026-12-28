import { type MouseEvent, useCallback, useEffect, useState } from "react";
import { Icon } from "../Icon";
import type { Ipc, SfeError, ShellEntry } from "../ipc";

interface Props {
  ipc: Ipc;
  root: "computer" | "network";
  reload: number;
  /** Mục là thư mục thật trên đĩa thì sang Danh sách. */
  onGo(path: string): void;
  onError(message: string): void;
}

const onDisk = (parsing: string) => /^([a-z]:\\|\\\\[^\\]+\\[^\\]+)/i.test(parsing);

/** Máy này và Mạng: điện thoại, máy ảnh, máy trong mạng, FTP. */
export function ShellBrowser({ ipc, root, reload, onGo, onError }: Props) {
  /** Đường đi từ gốc, không tính gốc. */
  const [trail, setTrail] = useState<{ name: string; parsing: string }[]>([]);
  const [items, setItems] = useState<ShellEntry[]>();
  const [chosen, setChosen] = useState(new Set<string>());
  const [message, setMessage] = useState("");
  const [address, setAddress] = useState("");
  const fail = useCallback((e: SfeError) => onError(e.message), [onError]);
  const place = trail.at(-1)?.parsing ?? root;
  useEffect(() => setTrail([]), [root]);
  useEffect(() => {
    let stale = false;
    setItems(undefined);
    setChosen(new Set());
    setMessage("");
    ipc.shellList(place).then(
      (list) => !stale && setItems(list),
      (e: SfeError) => !stale && (setItems([]), setMessage(e.message)),
    );
    return () => void (stale = true);
  }, [ipc, place, reload]);

  const pick = (parsing: string, e: MouseEvent) =>
    setChosen((old) => {
      if (!e.ctrlKey) return new Set([parsing]);
      const next = new Set(old);
      if (!next.delete(parsing)) next.add(parsing);
      return next;
    });
  const open = (item: ShellEntry) => {
    if (!item.folder) return void ipc.shellOpen(item.parsing).catch(fail);
    if (onDisk(item.parsing)) return onGo(item.parsing);
    setTrail([...trail, item]);
  };

  return (
    <section className="bin" aria-label={root === "computer" ? "Máy này" : "Mạng"}>
      <div className="bin-actions">
        <button type="button" className="secondary" disabled={!trail.length} onClick={() => setTrail(trail.slice(0, -1))}>
          Lên một cấp
        </button>
        <button
          type="button"
          className="secondary"
          disabled={!chosen.size}
          onClick={() => void ipc.shellCopyToDownloads([...chosen]).then((dest) => setMessage(`Đang chép vào ${dest}`), fail)}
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
      <table>
        <tbody>
          {items?.map((item) => (
            <tr key={item.parsing} aria-selected={chosen.has(item.parsing)} onClick={(e) => pick(item.parsing, e)} onDoubleClick={() => open(item)}>
              <td>
                <Icon name={item.folder ? "folder" : "doc"} /> {item.name}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}
