import { useCallback, useEffect, useReducer, useRef } from "react";
import type { Group, Ipc, Page, Row, SfeError } from "../ipc";
import { useLatest } from "../lib/hooks";

const BLOCK = 200;
/** Cached page count, enough for smooth scrolling without RAM growing with folder size. */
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
  /** Row with this `id`, if present in cached pages. */
  find(id: number): Row | undefined;
  /** Index of `id` in cached pages. Present only when `id` stays valid across order changes. */
  locate?(id: number): number | undefined;
  ensure(start: number, end: number): void;
  /** `id`s at positions `start..=end`, including unloaded rows. */
  idsIn(start: number, end: number): Promise<number[]>;
  reload(): void;
}

/** Events from the active session. */
type News<X> = { error: SfeError } | { version: number; total: number; done: boolean; extra?: X };

/** Row source: a folder or search results. */
export interface PageSource<V, X, O> {
  /** `again`: user triggered a refresh. */
  open(key: string, again: boolean, view: V, onNews: (news: News<X>) => void): Promise<{ session: number; opened: O; viewError?: SfeError | null }>;
  setView(session: number, view: V): Promise<number>;
  /** Re-send this view after reading finishes (sorting by per-file metadata). */
  resend?(view: V): boolean;
  /** Keep showing existing rows while waiting for pages of the new order. */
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
  /** Error from the most recent view update. */
  viewError?: SfeError;
  sentView: string;
  /** Pending `setView`: only one call in flight at a time so updates arrive in user order. */
  sending: boolean;
  blocks: Map<number, Row[]>;
  /** Pages from the previous order, kept for temporary display. */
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

/** Once the order changes, all cached pages are at the wrong offsets. */
function adopt<X, O>(s: Store<X, O>, version: number, keep = false) {
  if (version <= s.version) return;
  s.version = version;
  if (keep && s.blocks.size) s.old = new Map(s.blocks);
  s.blocks.clear();
  s.pending.clear();
  s.failures.clear();
}

/**
 * Keeps a session for `key` and caches pages around the viewport. Opens nothing when `key` is
 * `undefined`. `source` must stay stable across renders.
 */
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
          // Drop pages from the old order; the next render will request them again.
          if (page.version >= s.version) {
            adopt(s, page.version, source.keepRows);
            s.total = page.total;
            s.groups = page.groups;
            s.blocks.set(block, page.rows);
            s.old.delete(block);
            // Map preserves insertion order, so the first key is the least recently viewed page.
            if (s.blocks.size > MAX_BLOCKS) s.blocks.delete(s.blocks.keys().next().value!);
          }
          redraw();
        },
        () => {
          const failed = (s.failures.get(wanted) ?? 0) + 1;
          s.failures.set(wanted, failed);
          if (failed >= ATTEMPTS) return; // key stays in `pending` so it is not requested again
          setTimeout(() => {
            s.pending.delete(wanted);
            if (store.current === s) redraw();
          }, RETRY_MS);
        },
      );
    },
    [ipc, source],
  );

  /** Send the latest view if not yet sent; if a request is in flight, send after it returns. */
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
            if (store.current === s) fetchBlock(s, 0); // filter can change the total row count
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
  /** Search only within pages of the current order. */
  const locate = (id: number) => {
    for (const [block, rows] of store.current.blocks) {
      const at = rows.findIndex((r) => r.id === id);
      if (at >= 0) return block * BLOCK + at;
    }
  };
  return { listing, locate, extra: s.extra, opened: s.opened, viewError: s.viewError };
}
