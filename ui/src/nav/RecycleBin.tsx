import { useCallback, useEffect, useState } from "react";
import { t, tm } from "../i18n";
import { formatDate, formatSize } from "../listing/format";
import type { Ipc, SfeError, Trashed } from "../ipc";
import { ConfirmDialog } from "../ops/ConfirmDialog";
import { useListPage } from "./useListPage";

/** Recycle Bin page: view, restore, and empty. */
export function RecycleBin({ ipc, reload, onError }: { ipc: Ipc; reload: number; onError(message: string): void }) {
  const [items, setItems] = useState<Trashed[]>();
  const [message, setMessage] = useState("");
  const [asking, setAsking] = useState(false);
  const fail = useCallback((e: SfeError) => onError(e.message), [onError]);
  const list = useListPage({
    keys: items?.map((i) => i.id) ?? [],
    label: t("Mục trong Thùng rác"),
    entries: (ids) => [
      { label: t("Khôi phục"), icon: "undo", run: () => restore(ids) },
      { label: t("Chọn tất cả"), icon: "selectAll", keys: "Ctrl A", run: () => list.selectAll() },
    ],
  });
  const load = useCallback(() => {
    ipc.binList().then((found) => {
      setItems(found);
      list.clear();
    }, fail);
  }, [ipc, fail]);
  useEffect(load, [load, reload]);

  const restore = (ids: string[]) =>
    void ipc.binRestore(ids).then((summary) => {
      setMessage(summary.message);
      load();
    }, fail);

  return (
    <section className="bin" aria-label={t("Thùng rác")}>
      <div className="bin-actions">
        <button type="button" className="secondary" disabled={!list.chosen.length} onClick={() => restore(list.chosen)}>
          {t("Khôi phục")}
        </button>
        <button type="button" className="secondary" disabled={!items?.length} onClick={() => setAsking(true)}>
          {t("Dọn sạch Thùng rác")}
        </button>
        <span role="status">{tm(message)}</span>
      </div>
      {items && !items.length ? (
        <p>{t("Thùng rác trống.")}</p>
      ) : (
        <table {...list.table}>
          <thead>
            <tr>
              <th>{t("Tên")}</th>
              <th>{t("Vị trí cũ")}</th>
              <th>{t("Ngày xóa")}</th>
              <th>{t("Kích thước")}</th>
            </tr>
          </thead>
          <tbody>
            {items?.map((item) => (
              <tr key={item.id} {...list.row(item.id)}>
                <td>{item.name}</td>
                <td title={item.from}>{item.from}</td>
                <td>{formatDate(item.deletedMs)}</td>
                <td>{item.folder ? "" : formatSize(item.size)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {list.menu}
      {asking && (
        <ConfirmDialog
          title={t("Dọn sạch Thùng rác?")}
          text={t("{0} mục sẽ bị xóa vĩnh viễn và không lấy lại được.", items?.length ?? 0)}
          action={t("Dọn sạch")}
          onConfirm={() => {
            setAsking(false);
            void ipc.binEmpty().then(() => {
              setMessage(t("Đã dọn sạch Thùng rác"));
              load();
            }, fail);
          }}
          onClose={() => setAsking(false)}
        />
      )}
    </section>
  );
}
