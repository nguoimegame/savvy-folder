import { useMemo } from "react";
import type { Ipc, View } from "../ipc";
import { type ListingApi, type PageSource, usePages } from "./usePages";

export { type ListingApi, MAX_BLOCKS, RETRY_MS } from "./usePages";

/** Direct items inside a folder. */
/** Opens nothing when `path` is `undefined`. */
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
      // Folder auto-refreshed: keep old rows until new pages arrive to avoid flicker.
      keepRows: true,
    }),
    [ipc, pane],
  );
  return usePages(ipc, path, view, source).listing;
}
