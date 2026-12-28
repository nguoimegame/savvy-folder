import { useCallback, useEffect, useState } from "react";
import { formatDate, formatSize } from "../listing/format";
import type { Ipc, SfeError, Trashed } from "../ipc";
import { ConfirmDialog } from "../ops/ConfirmDialog";
import { useListPage } from "./useListPage";

/** Trang Thùng rác: xem, khôi phục, dọn sạch. */
export function RecycleBin({ ipc, reload, onError }: { ipc: Ipc; reload: number; onError(message: string): void }) {
  const [items, setItems] = useState<Trashed[]>();
  const [message, setMessage] = useState("");
  const [asking, setAsking] = useState(false);
  const fail = useCallback((e: SfeError) => onError(e.message), [onError]);
  const list = useListPage({
    keys: items?.map((i) => i.id) ?? [],
    label: "Mục trong Thùng rác",
    entries: (ids) => [
      { label: "Khôi phục", run: () => restore(ids) },
      { label: "Chọn tất cả", keys: "Ctrl A", run: () => list.selectAll() },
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
    <section className="bin" aria-label="Thùng rác">
      <div className="bin-actions">
        <button type="button" className="secondary" disabled={!list.chosen.length} onClick={() => restore(list.chosen)}>
          Khôi phục
        </button>
        <button type="button" className="secondary" disabled={!items?.length} onClick={() => setAsking(true)}>
          Dọn sạch Thùng rác
        </button>
        <span role="status">{message}</span>
      </div>
      {items && !items.length ? (
        <p>Thùng rác trống.</p>
      ) : (
        <table {...list.table}>
          <thead>
            <tr>
              <th>Tên</th>
              <th>Vị trí cũ</th>
              <th>Ngày xóa</th>
              <th>Kích thước</th>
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
          title="Dọn sạch Thùng rác?"
          text={`${items?.length ?? 0} mục sẽ bị xóa vĩnh viễn và không lấy lại được.`}
          action="Dọn sạch"
          onConfirm={() => {
            setAsking(false);
            void ipc.binEmpty().then(() => {
              setMessage("Đã dọn sạch Thùng rác");
              load();
            }, fail);
          }}
          onClose={() => setAsking(false)}
        />
      )}
    </section>
  );
}
