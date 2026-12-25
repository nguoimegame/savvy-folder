import { useCallback, useEffect, useReducer, useRef } from "react";
import type { Ipc, Page, Row, SfeError, View } from "../ipc";

const BLOCK = 200;

export interface ListingApi {
  total: number;
  version: number;
  done: boolean;
  error?: SfeError;
  session?: number;
  row(i: number): Row | undefined;
  /** Dòng có `id` này, nếu nó nằm trong các trang đang giữ. */
  find(id: number): Row | undefined;
  ensure(start: number, end: number): void;
  reload(): void;
}

interface Store {
  session?: number;
  total: number;
  version: number;
  done: boolean;
  error?: SfeError;
  sentView: string;
  /** set_view phải đến Rust đúng thứ tự người dùng bấm. */
  chain: Promise<void>;
  blocks: Map<number, Row[]>;
  pending: Set<string>;
}

const fresh = (sentView = ""): Store => ({
  total: 0,
  version: 0,
  done: false,
  sentView,
  chain: Promise.resolve(),
  blocks: new Map(),
  pending: new Set(),
});

/** Thứ tự đã đổi thì mọi trang đang giữ đều sai chỗ. */
function adopt(s: Store, version: number) {
  if (version <= s.version) return;
  s.version = version;
  s.blocks.clear();
  s.pending.clear();
}

export function useListing(ipc: Ipc, path: string, view: View): ListingApi {
  const [nonce, reload] = useReducer((n: number) => n + 1, 0);
  const [, redraw] = useReducer((n: number) => n + 1, 0);
  const store = useRef(fresh());
  const viewRef = useRef(view);
  viewRef.current = view;

  useEffect(() => {
    const s = fresh(JSON.stringify(viewRef.current));
    store.current = s;
    redraw();
    let closed = false;
    performance.mark("sfe:open");
    ipc
      .openDir(path, viewRef.current, (e) => {
        if (store.current !== s) return;
        if (e.type === "failed") {
          s.error = e.error;
        } else {
          adopt(s, e.version);
          if (e.version === s.version) s.total = e.total;
          if (e.type === "done") s.done = true;
        }
        redraw();
      })
      .then((session) => {
        if (closed) return void ipc.closeDir(session);
        s.session = session;
        redraw();
      });
    return () => {
      closed = true;
      if (s.session !== undefined) void ipc.closeDir(s.session);
    };
  }, [ipc, path, nonce]);

  const fetchBlock = useCallback(
    (s: Store, block: number) => {
      const key = `${s.version}:${block}`;
      if (s.session === undefined || s.blocks.has(block) || s.pending.has(key)) return;
      s.pending.add(key);
      ipc.rows(s.session, block * BLOCK, BLOCK).then(
        (page: Page) => {
          s.pending.delete(key);
          if (store.current !== s) return;
          // Trang của thứ tự cũ thì bỏ; lần vẽ sau sẽ xin lại.
          if (page.version >= s.version) {
            adopt(s, page.version);
            s.total = page.total;
            s.blocks.set(block, page.rows);
          }
          redraw();
        },
        () => {},
      );
    },
    [ipc],
  );

  const viewKey = JSON.stringify(view);
  const session = store.current.session;
  useEffect(() => {
    const s = store.current;
    if (s.session === undefined || s.sentView === viewKey) return;
    s.sentView = viewKey;
    const open = s.session;
    const next = viewRef.current;
    s.chain = s.chain
      .then(() => ipc.setView(open, next))
      .then((version) => {
        if (store.current !== s) return;
        adopt(s, version);
        fetchBlock(s, 0); // bộ lọc có thể đổi tổng số dòng
        redraw();
      })
      .catch(() => {});
  }, [ipc, viewKey, session, fetchBlock]);

  const ensure = useCallback(
    (start: number, end: number) => {
      for (let block = Math.floor(start / BLOCK); block <= Math.floor(end / BLOCK); block++) {
        fetchBlock(store.current, block);
      }
    },
    [fetchBlock],
  );

  const s = store.current;
  return {
    total: s.total,
    version: s.version,
    done: s.done,
    error: s.error,
    session: s.session,
    row: (i) => store.current.blocks.get(Math.floor(i / BLOCK))?.[i % BLOCK],
    find: (id) => {
      for (const rows of store.current.blocks.values()) {
        const row = rows.find((r) => r.id === id);
        if (row) return row;
      }
    },
    ensure,
    reload,
  };
}
