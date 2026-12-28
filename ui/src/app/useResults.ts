import { useEffect, useRef, useState } from "react";
import type { Deep } from "../search/DeepSearch";
import { loadSearches, remembered, toggled } from "../search/saved";
import type { Explorer } from "./useExplorer";

/** Phần riêng của tìm kiếm: câu đã nhớ, và các cách tìm khác phủ lên bảng kết quả. */
export function useResults(explorer: Explorer) {
  const { query, searching, found, rows, current, path, history, search, setSelected, setReveal, focusGrid } = explorer;
  const [searches, setSearches] = useState(loadSearches);
  const [deep, setDeep] = useState<Deep>();
  // Gõ câu khác hay rời tìm kiếm thì bỏ kết quả của Windows.
  const keepDeep = useRef(false);
  useEffect(() => {
    if (keepDeep.current) keepDeep.current = false;
    else setDeep(undefined);
  }, [query, searching]);
  useEffect(() => {
    const text = query.trim();
    if (!text) return;
    // Chỉ nhớ câu đã đứng yên một lúc, không nhớ từng chữ đang gõ.
    const wait = setTimeout(() => setSearches((all) => remembered(all, text)), 1500);
    return () => clearTimeout(wait);
  }, [query]);

  const searchDeep = (next: Deep) => {
    setDeep(next);
    // Kết quả phủ lên bảng: không được còn gì chọn ở phía sau.
    setSelected(new Set());
  };

  return {
    searches,
    deep,
    searchDeep,
    closeDeep: () => setDeep(undefined),
    saved: searches.saved.includes(query.trim()),
    toggleSaved: () => setSearches((all) => toggled(all, query.trim())),
    /** Câu tìm sai ngay từ lúc mở thì chưa có kết quả nào, nên cũng coi như trống. */
    blank: !query.trim() || (!!found.queryError && !found.total),
    /** Từ ô tìm sang kết quả đầu tiên. */
    enter() {
      const { session, version } = rows;
      if (session === undefined || !rows.total || (searching && deep)) return;
      focusGrid();
      setReveal({ at: 0, version });
      void rows.idsIn(0, 0).then((ids) => current.current === session && setSelected(new Set(ids)), () => {});
    },
    /** Mọi file ở các cấp dưới, trong một danh sách. */
    flatten() {
      search();
      history.update({ query: "file:" });
    },
    showLabelled() {
      keepDeep.current = !searching;
      search();
      searchDeep({ query: "", path, kind: "labels" });
    },
  };
}
