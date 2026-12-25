import { useMemo } from "react";
import type { Ipc, SearchOpened, SearchStatus, SearchView } from "../ipc";
import { type ListingApi, type PageSource, usePages } from "../listing/usePages";

export interface SearchApi extends ListingApi {
  status?: SearchStatus;
  opened?: SearchOpened;
  /** Câu tìm viết sai; các dòng đang hiện là của câu đúng gần nhất. */
  queryError?: string;
  /** Ngừng đọc, giữ phần đã có. */
  stop(): void;
}

/** Kết quả tìm trong `path` và mọi cấp bên dưới. `path` là `undefined` khi không tìm. */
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
    if (session !== undefined) ipc.searchStop(session).catch(() => {}); // phiên vừa đóng thì đã ngừng rồi
  };
  return { ...listing, locate, status: extra, opened, queryError: viewError?.message, stop };
}
