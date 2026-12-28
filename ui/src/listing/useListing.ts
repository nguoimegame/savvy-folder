import { useMemo } from "react";
import type { Ipc, View } from "../ipc";
import { type ListingApi, type PageSource, usePages } from "./usePages";

export { type ListingApi, MAX_BLOCKS, RETRY_MS } from "./usePages";

/** Các mục nằm ngay trong một thư mục. */
/** `path` là `undefined` thì không mở gì. */
export function useListing(ipc: Ipc, path: string | undefined, view: View, pane = 0): ListingApi {
  const source = useMemo<PageSource<View, undefined, undefined>>(
    () => ({
      async open(path, _again, view, onNews) {
        performance.mark("sfe:open");
        const session = await ipc.openDir(path, view, (e) =>
          onNews(e.type === "failed" ? { error: e.error } : { version: e.version, total: e.total, done: e.type !== "progress" }),
          ...(pane ? [pane] : []),
        );
        return { session, opened: undefined };
      },
      setView: (session, view) => ipc.setView(session, view),
      resend: (view) => view.key === "dimensions" || view.key === "author",
      // Thư mục tự đọc lại: giữ các dòng cũ tới khi có trang mới, để bảng không chớp.
      keepRows: true,
    }),
    [ipc, pane],
  );
  return usePages(ipc, path, view, source).listing;
}
