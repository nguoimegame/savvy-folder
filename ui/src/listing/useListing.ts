import { useCallback, useEffect, useReducer, useRef } from "react";
import type { Ipc, Page, Row, SfeError, View } from "../ipc";

const BLOCK = 200;
/** Số trang giữ lại, đủ cuộn qua lại mà RAM không tăng theo cỡ thư mục. */
export const MAX_BLOCKS = 20;
export const RETRY_MS = 300;
const ATTEMPTS = 3;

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
  /** `id` ở các vị trí `start..=end`, kể cả những dòng chưa tải. */
  idsIn(start: number, end: number): Promise<number[]>;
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
  failures: Map<string, number>;
}

const fresh = (sentView = ""): Store => ({
  total: 0,
  version: 0,
  done: false,
  sentView,
  chain: Promise.resolve(),
  blocks: new Map(),
  pending: new Set(),
  failures: new Map(),
});

/** Thứ tự đã đổi thì mọi trang đang giữ đều sai chỗ. */
function adopt(s: Store, version: number) {
  if (version <= s.version) return;
  s.version = version;
  s.blocks.clear();
  s.pending.clear();
  s.failures.clear();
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
            // Map giữ thứ tự chèn, nên khóa đầu là trang lâu nhất chưa nhìn tới.
            if (s.blocks.size > MAX_BLOCKS) s.blocks.delete(s.blocks.keys().next().value!);
          }
          redraw();
        },
        () => {
          const failed = (s.failures.get(key) ?? 0) + 1;
          s.failures.set(key, failed);
          if (failed >= ATTEMPTS) return; // khóa ở lại trong `pending`, không xin nữa
          setTimeout(() => {
            s.pending.delete(key);
            if (store.current === s) redraw();
          }, RETRY_MS);
        },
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
        const s = store.current;
        const rows = s.blocks.get(block);
        if (rows) {
          s.blocks.delete(block);
          s.blocks.set(block, rows);
        } else fetchBlock(s, block);
      }
    },
    [fetchBlock],
  );

  const idsIn = useCallback(
    (start: number, end: number) => {
      const s = store.current;
      return s.session === undefined ? Promise.resolve([]) : ipc.idsIn(s.session, start, end);
    },
    [ipc],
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
    idsIn,
    reload,
  };
}
