import { useCallback, useEffect, useState } from "react";
import { t, tm } from "../i18n";
import { Icon } from "../Icon";
import type { Ipc, SfeError, ShellEntry } from "../ipc";
import { useListPage } from "./useListPage";

interface Props {
  ipc: Ipc;
  reload: number;
  /** If the item is a real folder on disk, switch to List view. */
  onGo(path: string): void;
  onNewTab(path: string): void;
  onError(message: string): void;
  /** Viewing a phone or camera instead of Network. */
  device?: { name: string; parsing: string };
}

const onDisk = (parsing: string) => /^([a-z]:\\|\\\\[^\\]+\\[^\\]+)/i.test(parsing);

/** Network: network hosts, FTP, SFTP. */
export function ShellBrowser({ ipc, reload, onGo, onNewTab, onError, device }: Props) {
  /** Path from the root, excluding the root itself. */
  const [trail, setTrail] = useState<{ name: string; parsing: string }[]>([]);
  const [items, setItems] = useState<ShellEntry[]>();
  const [message, setMessage] = useState("");
  const [address, setAddress] = useState("");
  const fail = useCallback((e: SfeError) => onError(e.message), [onError]);
  const place = trail.at(-1)?.parsing ?? device?.parsing ?? "network";
  /** The Network root is only a host list and cannot be pasted into. */
  const writable = trail.length > 0 || !!device;
  const label = device?.name ?? t("Mạng");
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
  const copy = (parsing: string[]) => void ipc.shellCopyToDownloads(parsing).then((dest) => setMessage(t("Đang chép vào {0}", dest)), fail);
  const list = useListPage({
    keys: items?.map((i) => i.parsing) ?? [],
    label: t("Mục trong {0}", label),
    open: (chosen) => {
      const item = entry(chosen[0]);
      if (item) open(item);
    },
    entries: (chosen) => {
      const one = chosen.length === 1 ? entry(chosen[0]) : undefined;
      return [
        ...(one ? [{ label: t("Mở"), icon: "open" as const, keys: "Enter", run: () => open(one) }] : []),
        ...(one?.folder && onDisk(one.parsing) ? [{ label: t("Mở trong tab mới"), icon: "open" as const, run: () => onNewTab(one.parsing) }] : []),
        { label: t("Chép vào Tải xuống"), icon: "copy", run: () => copy(chosen) },
      ];
    },
  });
  const open = (item: ShellEntry) => {
    // Files on SFTP must be downloaded before they can be opened.
    if (!item.folder) return /^sftp:/i.test(item.parsing) ? copy([item.parsing]) : void ipc.shellOpen(item.parsing).catch(fail);
    if (onDisk(item.parsing)) return onGo(item.parsing);
    setTrail([...trail, item]);
  };

  return (
    <section className="bin" aria-label={label}>
      <div className="bin-actions">
        <button type="button" className="secondary" disabled={!trail.length} onClick={() => setTrail(trail.slice(0, -1))}>
          {t("Lên một cấp")}
        </button>
        <button
          type="button"
          className="secondary"
          disabled={!list.chosen.length}
          onClick={() => copy(list.chosen)}
        >
          {t("Chép vào Tải xuống")}
        </button>
        <button
          type="button"
          className="secondary"
          disabled={!writable || !items}
          onClick={() => {
            setMessage(t("Đang dán…"));
            void ipc.shellPaste(place).then(setMessage, (e: SfeError) => (setMessage(""), fail(e)));
          }}
        >
          {t("Dán vào đây")}
        </button>
        {!device && (
          <>
        <button type="button" className="secondary" onClick={() => void ipc.mapDrive(true).catch(fail)}>
          {t("Gắn ổ mạng…")}
        </button>
        <button type="button" className="secondary" onClick={() => void ipc.mapDrive(false).catch(fail)}>
          {t("Ngắt ổ mạng…")}
        </button>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            const to = address.trim();
            if (/^(s?ftp:\/\/|\\\\)./i.test(to)) setTrail([{ name: to, parsing: to }]);
            else setMessage(t("Gõ địa chỉ dạng sftp://tên@máy, ftp://máy hoặc \\\\máy"));
          }}
        >
          <input aria-label={t("Địa chỉ FTP, SFTP hoặc máy")} placeholder={t("sftp://, ftp:// hoặc \\máy")} value={address} onChange={(e) => setAddress(e.target.value)} />
        </form>
          </>
        )}
        <span role="status">{message ? tm(message) : items ? trail.map((t) => t.name).join(" › ") : t("Đang đọc…")}</span>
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
