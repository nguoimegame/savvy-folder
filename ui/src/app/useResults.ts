import { useEffect, useRef, useState } from "react";
import type { Deep } from "../search/DeepSearch";
import { loadSearches, remembered, toggled } from "../search/saved";
import type { Explorer } from "./useExplorer";

/** Search-specific state: saved queries and alternative search modes overlaid on the results
    table. */
export function useResults(explorer: Explorer) {
  const { query, searching, found, rows, current, path, history, search, setSelected, setReveal, focusGrid } = explorer;
  const [searches, setSearches] = useState(loadSearches);
  const [deep, setDeep] = useState<Deep>();
  // Typing a different query or leaving search discards Windows Search results.
  const keepDeep = useRef(false);
  useEffect(() => {
    if (keepDeep.current) keepDeep.current = false;
    else setDeep(undefined);
  }, [query, searching]);
  useEffect(() => {
    const text = query.trim();
    if (!text) return;
    // Only record queries that have settled for a moment, not every keystroke.
    const wait = setTimeout(() => setSearches((all) => remembered(all, text)), 1500);
    return () => clearTimeout(wait);
  }, [query]);

  const searchDeep = (next: Deep) => {
    setDeep(next);
    // Results overlay the table: nothing behind them may remain selected.
    setSelected(new Set());
  };

  return {
    searches,
    deep,
    searchDeep,
    closeDeep: () => setDeep(undefined),
    saved: searches.saved.includes(query.trim()),
    toggleSaved: () => setSearches((all) => toggled(all, query.trim())),
    /** A query invalid from the start has no results yet, so treat it as empty too. */
    blank: !query.trim() || (!!found.queryError && !found.total),
    /** Move from the search box to the first result. */
    enter() {
      const { session, version } = rows;
      if (session === undefined || !rows.total || (searching && deep)) return;
      focusGrid();
      setReveal({ at: 0, version });
      void rows.idsIn(0, 0).then((ids) => current.current === session && setSelected(new Set(ids)), () => {});
    },
    /** All files in nested levels, in a single flat list. */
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
