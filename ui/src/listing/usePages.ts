import { useCallback, useEffect, useReducer, useRef } from "react";
import type { Group, Ipc, Page, Row, SfeError } from "../ipc";
import { useLatest } from "../lib/hooks";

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
  groups?: Group[];
  row(i: number): Row | undefined;
  /** Dòng có `id` này, nếu nó nằm trong các trang đang giữ. */
  find(id: number): Row | undefined;
  /** Vị trí của `id` trong các trang đang giữ. Chỉ có khi `id` vẫn đúng lúc thứ tự đổi. */
  locate?(id: number): number | undefined;
  ensure(start: number, end: number): void;
  /** `id` ở các vị trí `start..=end`, kể cả những dòng chưa tải. */
  idsIn(start: number, end: number): Promise<number[]>;
  reload(): void;
}

/** Tin từ phiên đang mở. */
type News<X> = { error: SfeError } | { version: number; total: number; done: boolean; extra?: X };

/** Nơi lấy các dòng: một thư mục, hoặc kết quả tìm kiếm. */
export interface PageSource<V, X, O> {
  /** `again`: người dùng bấm đọc lại. */
  open(key: string, again: boolean, view: V, onNews: (news: News<X>) => void): Promise<{ session: number; opened: O; viewError?: SfeError | null }>;
  setView(session: number, view: V): Promise<number>;
  /** Đọc xong rồi phải gửi lại cách hiện này (sắp theo thứ phải đọc từ từng file). */
  resend?(view: V): boolean;
  /** Vẫn hiện các dòng đang có trong lúc chờ trang của thứ tự mới. */
  keepRows?: boolean;
}

interface Store<X, O> {
  session?: number;
  total: number;
  version: number;
  done: boolean;
  error?: SfeError;
  groups?: Group[];
  extra?: X;
  opened?: O;
  /** Lỗi của lần đổi cách hiện gần nhất. */
  viewError?: SfeError;
  sentView: string;
  /** Đang chờ `setView`: mỗi lúc chỉ một lời gọi, nên chúng đến đúng thứ tự người dùng bấm. */
  sending: boolean;
  blocks: Map<number, Row[]>;
  /** Trang của thứ tự trước, để hiện tạm. */
  old: Map<number, Row[]>;
  pending: Set<string>;
  failures: Map<string, number>;
}

const fresh = <X, O>(sentView = ""): Store<X, O> => ({
  total: 0,
  version: 0,
  done: false,
  sentView,
  sending: false,
  blocks: new Map(),
  old: new Map(),
  pending: new Set(),
  failures: new Map(),
});

/** Thứ tự đã đổi thì mọi trang đang giữ đều sai chỗ. */
function adopt<X, O>(s: Store<X, O>, version: number, keep = false) {
  if (version <= s.version) return;
  s.version = version;
  if (keep && s.blocks.size) s.old = new Map(s.blocks);
  s.blocks.clear();
  s.pending.clear();
  s.failures.clear();
}

/** Giữ phiên cho `key` và các trang quanh chỗ đang nhìn. `key` là `undefined` thì không mở gì.
 * `source` phải không đổi giữa các lần vẽ. */
export function usePages<V, X, O>(ipc: Ipc, key: string | undefined, view: V, source: PageSource<V, X, O>) {
  const [nonce, bump] = useReducer((n: number) => n + 1, 0);
  const [, redraw] = useReducer((n: number) => n + 1, 0);
  const store = useRef<Store<X, O>>(null!);
  store.current ??= fresh();
  const again = useRef(false);
  const viewRef = useLatest(view);

  const reload = useCallback(() => {
    again.current = true;
    bump();
  }, []);

  useEffect(() => {
    const s = fresh<X, O>(JSON.stringify(viewRef.current));
    store.current = s;
    redraw();
    const forced = again.current;
    again.current = false;
    if (key === undefined) return;
    let closed = false;
    source
      .open(key, forced, viewRef.current, (news) => {
        if (closed) return;
        if ("error" in news) {
          s.error = news.error;
        } else {
          s.error = undefined;
          adopt(s, news.version, source.keepRows);
          if (news.version === s.version) s.total = news.total;
          s.done = news.done;
          if (news.done && source.resend?.(viewRef.current)) s.sentView = "";
          s.extra = news.extra;
        }
        redraw();
      })
      .then(
        ({ session, opened, viewError }) => {
          if (closed) return void ipc.closeDir(session);
          s.session = session;
          s.opened = opened;
          s.viewError = viewError ?? undefined;
          redraw();
        },
        (error: SfeError) => {
          if (closed) return;
          s.error = error;
          redraw();
        },
      );
    return () => {
      closed = true;
      if (s.session !== undefined) void ipc.closeDir(s.session);
    };
  }, [ipc, key, nonce, source]);

  const fetchBlock = useCallback(
    (s: Store<X, O>, block: number) => {
      const wanted = `${s.version}:${block}`;
      if (s.session === undefined || s.blocks.has(block) || s.pending.has(wanted)) return;
      s.pending.add(wanted);
      ipc.rows(s.session, block * BLOCK, BLOCK).then(
        (page: Page) => {
          s.pending.delete(wanted);
          if (store.current !== s) return;
          // Trang của thứ tự cũ thì bỏ; lần vẽ sau sẽ xin lại.
          if (page.version >= s.version) {
            adopt(s, page.version, source.keepRows);
            s.total = page.total;
            s.groups = page.groups;
            s.blocks.set(block, page.rows);
            s.old.delete(block);
            // Map giữ thứ tự chèn, nên khóa đầu là trang lâu nhất chưa nhìn tới.
            if (s.blocks.size > MAX_BLOCKS) s.blocks.delete(s.blocks.keys().next().value!);
          }
          redraw();
        },
        () => {
          const failed = (s.failures.get(wanted) ?? 0) + 1;
          s.failures.set(wanted, failed);
          if (failed >= ATTEMPTS) return; // khóa ở lại trong `pending`, không xin nữa
          setTimeout(() => {
            s.pending.delete(wanted);
            if (store.current === s) redraw();
          }, RETRY_MS);
        },
      );
    },
    [ipc, source],
  );

  /** Gửi cách hiện mới nhất, nếu chưa gửi. Đang chờ câu trả lời thì gửi sau khi có. */
  const sendView = useCallback(
    (s: Store<X, O>) => {
      const latest = JSON.stringify(viewRef.current);
      if (store.current !== s || s.session === undefined || s.sending || s.sentView === latest) return;
      s.sentView = latest;
      s.sending = true;
      source
        .setView(s.session, viewRef.current)
        .then(
          (version) => {
            s.viewError = undefined;
            adopt(s, version, source.keepRows);
            if (store.current === s) fetchBlock(s, 0); // bộ lọc có thể đổi tổng số dòng
          },
          (error: SfeError) => {
            s.viewError = error;
          },
        )
        .then(() => {
          s.sending = false;
          if (store.current !== s) return;
          redraw();
          sendView(s);
        });
    },
    [source, fetchBlock],
  );

  const viewKey = JSON.stringify(view);
  const session = store.current.session;
  const stale = store.current.sentView === "";
  useEffect(() => sendView(store.current), [viewKey, session, stale, sendView]);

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
  const listing: ListingApi = {
    total: s.total,
    version: s.version,
    done: s.done,
    error: s.error,
    session: s.session,
    groups: s.groups,
    row(i) {
      const { blocks, old } = store.current;
      const block = Math.floor(i / BLOCK);
      return (blocks.get(block) ?? old.get(block))?.[i % BLOCK];
    },
    find(id) {
      const { blocks, old } = store.current;
      for (const rows of [...blocks.values(), ...old.values()]) {
        const row = rows.find((r) => r.id === id);
        if (row) return row;
      }
    },
    ensure,
    idsIn,
    reload,
  };
  /** Chỉ tìm trong các trang của thứ tự đang hiện. */
  const locate = (id: number) => {
    for (const [block, rows] of store.current.blocks) {
      const at = rows.findIndex((r) => r.id === id);
      if (at >= 0) return block * BLOCK + at;
    }
  };
  return { listing, locate, extra: s.extra, opened: s.opened, viewError: s.viewError };
}
