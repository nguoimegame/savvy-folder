import { useEffect, useRef, useState } from "react";
import type { Ipc, Row } from "../ipc";
import { useLoaded, useWindowEvent } from "../lib/hooks";
import type { Explorer } from "./useExplorer";

const NONE: ReadonlySet<number> = new Set();

/** Những gì biết được về các mục đang chọn. */
export function useSelection(ipc: Ipc, explorer: Explorer) {
  const { rows, selected, setSelected, only, searching, onMap, atHome, current } = explorer;
  const { session, version } = rows;

  /** Tổng dung lượng các mục đang chọn; có thư mục thì không biết. */
  const size = useLoaded(
    async () => (searching || session === undefined || !selected.size ? null : ipc.sizeOf(session, [...selected])),
    [ipc, selected, session, version, searching],
  ).value;

  // Nhớ dòng đang xem để khung xem không chớp khi danh sách được sắp xếp lại.
  const picked = useRef<{ session: number; row: Row }>(undefined);
  const one = only === undefined ? undefined : rows.find(only);
  if (one && session !== undefined) picked.current = { session, row: one };
  const viewed = picked.current?.row.id === only && picked.current?.session === session ? picked.current : undefined;

  /** Các mục đã Cắt, vẽ mờ. Quay về cửa sổ thì hỏi lại: app khác có thể đã đổi clipboard. */
  const [clipTick, setClipTick] = useState(0);
  const clipboardChanged = () => setClipTick((n) => n + 1);
  useWindowEvent("focus", clipboardChanged);
  const [cut, setCut] = useState<ReadonlySet<number>>(NONE);
  useEffect(() => {
    if (searching || session === undefined) return setCut(NONE);
    let stale = false;
    ipc.cutIds(session).then((ids) => !stale && setCut(new Set(ids)), () => {});
    return () => void (stale = true);
  }, [ipc, session, version, clipTick, searching]);

  /** Đang xem nhanh. Chỉ xem được đúng một mục của bảng; chọn khác đi thì đóng. */
  const [peeking, setPeeking] = useState(false);
  useEffect(() => {
    if (selected.size !== 1 || onMap || atHome) setPeeking(false);
  }, [selected, onMap, atHome]);

  const selectAll = (invert: boolean) => {
    if (session === undefined || !rows.total) return;
    void rows.idsIn(0, rows.total - 1).then(
      (ids) => current.current === session && setSelected(new Set(invert ? ids.filter((id) => !selected.has(id)) : ids)),
      () => {},
    );
  };

  return { one, viewed, size, cut, clipboardChanged, peeking, setPeeking, selectAll };
}
