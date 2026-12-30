import { useMemo } from "react";
import type { Ipc, SearchOpened, SearchStatus, SearchView } from "../ipc";
import { type ListingApi, type PageSource, usePages } from "../listing/usePages";

export interface SearchApi extends ListingApi {
  status?: SearchStatus;
  opened?: SearchOpened;
  /** Invalid search query; displayed rows are from the last valid query. */
  queryError?: string;
  /** Stop reading while keeping results already collected. */
  stop(): void;
}

/** Search results inside `path` and all subfolders. `path` is `undefined` when not searching. */
export function useSearch(ipc: Ipc, path: string | undefined, view: SearchView): SearchApi {
  const source = useMemo<PageSource<SearchView, SearchStatus, SearchOpened>>(
    () => ({
      async open(path, again, view, onNews) {
        performance.mark("sfe:open");
        const opened = await ipc.searchOpen(path, again, view, (e) => {
          if (e.type === "failed") return onNews({ error: e.error });
          const { type: _, ...status } = e;
          onNews({ version: e.version, total: e.total, done: e.phase !== "reading", extra: status });
        });
        return { session: opened.session, opened, viewError: opened.error };
      },
      setView: (session, view) => ipc.searchSetView(session, view),
      keepRows: true,
    }),
    [ipc],
  );
  const { listing, locate, extra, opened, viewError } = usePages(ipc, path, view, source);
  const { session } = listing;
  const stop = () => {
    if (session !== undefined) ipc.searchStop(session).catch(() => {}); // session just closed, already stopped
  };
  return { ...listing, locate, status: extra, opened, queryError: viewError?.message, stop };
}
