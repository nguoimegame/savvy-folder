import { useCallback, useEffect, useReducer, useRef } from "react";
import type { Ipc, SfeError, SpaceEvent, Tile, TileMap, TileRequest } from "../ipc";
import { keyOf } from "./tiles";

interface Want {
  width: number;
  height: number;
  depth: number;
  filter: string;
}

/** Currently rendered space map, along with the request that produced it. */
interface Painted extends TileMap {
  asked: TileRequest;
  /** Keys of tiles that just changed due to file changes. */
  lit: ReadonlySet<string>;
}

/** One open session. Changing folders or pressing F5 starts a new one, discarding old responses. */
export interface Opening {
  session?: number;
  focus: number;
  scannedMs: number | null;
  gap: boolean;
  phase: "scanning" | "done" | "stopped";
  /** Latest tree version reported by events. */
  version: number;
  files: number;
  bytes: number;
  unreadable: number;
  stale: boolean;
  /** Latest `changed` version not yet drawn on the map; 0 if none. */
  changed: number;
  /** On error, this session ends: no more requests are sent or responses accepted. */
  error?: SfeError;
  map?: Painted;
}

const fresh = (): Opening => ({
  focus: 0,
  scannedMs: null,
  gap: false,
  phase: "scanning",
  version: 0,
  files: 0,
  bytes: 0,
  unreadable: 0,
  stale: false,
  changed: 0,
});

const NONE: ReadonlySet<string> = new Set();

const same = (a: TileRequest, b: TileRequest) =>
  a.focus === b.focus && a.width === b.width && a.height === b.height && a.depth === b.depth && a.filter === b.filter;

/** Tiles that are new or resized compared to `before`. */
function altered(before: Tile[], after: Tile[]): ReadonlySet<string> {
  const known = new Map(before.map((t) => [keyOf(t), t]));
  return new Set(
    after
      .filter((t) => {
        const old = known.get(keyOf(t));
        return t.kind !== "free" && (!old || old.size !== t.size || old.files !== t.files || old.unreadable !== t.unreadable);
      })
      .map(keyOf),
  );
}

interface SpaceApi {
  /** Current open session. */
  at: Opening;
  /** Whether a previously captured `at` is still the current open session. */
  isCurrent(at: Opening): boolean;
  /** Rescan from scratch. */
  retry(): void;
  /** Clear the previous error. If the filter input is still invalid, its error reappears. */
  clearProblem(): void;
}

export function useSpace(ipc: Ipc, path: string, reload: number, want: Want, onProblem: (message: string) => void): SpaceApi {
  const [nonce, retry] = useReducer((n: number) => n + 1, 0);
  const [, redraw] = useReducer((n: number) => n + 1, 0);
  const store = useRef<Opening>(undefined!);
  store.current ??= fresh();
  const latest = useRef({ ipc, want, onProblem });
  latest.current = { ipc, want, onProblem };
  /** Waiting for a response, or cooling down after one. */
  const busy = useRef(false);
  const rest = useRef<ReturnType<typeof setTimeout>>(undefined);
  // If the filter is invalid, keep rendering with the last valid filter.
  const filters = useRef<{ good: string; bad?: { text: string; message: string } }>({ good: "" });

  /** Request tiles if the rendered map is stale. Only one request at a time: Rust locks the tree
   * while tiling, stalling the scan thread, so pause at least as long as the last response took. */
  const pump = useCallback(() => {
    const s = store.current;
    const wanted = (): TileRequest => {
      const { width, height, depth, filter } = latest.current.want;
      const { good, bad } = filters.current;
      return { focus: s.focus, width, height, depth, filter: filter === bad?.text ? good : filter };
    };
    const asked = wanted();
    if (busy.current || s.session === undefined || s.error || !asked.width || !asked.height) return;
    if (s.map && s.map.version >= s.version && same(s.map.asked, asked)) return;
    busy.current = true;
    const started = performance.now();
    const current = () => store.current === s && !s.error && same(asked, wanted());
    latest.current.ipc
      .spaceTiles(s.session, asked)
      .then(
        (map) => {
          if (!current()) return;
          filters.current.good = asked.filter;
          const before = s.map;
          const lit = s.changed && before && before.asked.depth === asked.depth && before.asked.filter === asked.filter;
          s.map = { ...map, asked, lit: lit ? altered(before.tiles, map.tiles) : NONE };
          // If the response predates `changed`, wait for the next one before flashing.
          if (map.version >= s.changed) s.changed = 0;
          redraw();
        },
        (error: SfeError) => {
          if (!current()) return;
          if (error.code === "invalid" && asked.filter !== filters.current.good) {
            filters.current.bad = { text: asked.filter, message: error.message };
            latest.current.onProblem(error.message);
            return;
          }
          s.error = error;
          s.map = undefined;
          redraw();
        },
      )
      .finally(() => {
        rest.current = setTimeout(() => {
          busy.current = false;
          pump();
        }, Math.ceil(performance.now() - started));
      });
  }, []);

  const opened = useRef<string>(undefined);
  useEffect(() => {
    const s = fresh();
    store.current = s;
    filters.current.bad = undefined;
    redraw();
    // Only F5 and Retry discard the scan result; switching folders reuses it when possible.
    const turn = `${reload}:${nonce}`;
    const force = opened.current !== undefined && opened.current !== turn;
    opened.current = turn;
    const receive = (e: SpaceEvent) => {
      if (store.current !== s || s.error) return;
      if (e.type === "failed") {
        s.error = e.error;
        s.map = undefined;
      } else if (e.type === "stale") {
        s.stale = true;
      } else {
        // `changed` does not change the phase: a stopped tree stays stopped.
        if (e.type !== "changed") s.phase = e.type === "progress" ? "scanning" : e.type;
        else if (e.version > (s.map?.version ?? 0)) s.changed = e.version;
        if ("unreadable" in e) s.unreadable = e.unreadable;
        s.version = Math.max(s.version, e.version);
        s.files = e.files;
        s.bytes = e.bytes;
        pump();
      }
      redraw();
    };
    ipc.spaceOpen(path, force, receive).then(
      ({ session, focus, scannedMs, gap }) => {
        if (store.current !== s) return;
        Object.assign(s, { session, focus, scannedMs, gap });
        pump();
        redraw();
      },
      (error: SfeError) => {
        if (store.current !== s) return;
        s.error = error;
        redraw();
      },
    );
  }, [ipc, path, reload, nonce, pump]);

  // Closing marks the scan result as possibly missing changes, so only close when leaving Space map.
  useEffect(
    () => () => {
      store.current = fresh();
      clearTimeout(rest.current);
      busy.current = false;
      void ipc.spaceClose();
    },
    [ipc],
  );

  useEffect(() => {
    if (filters.current.bad === undefined) return;
    filters.current.bad = undefined;
    latest.current.onProblem("");
  }, [want.filter]);
  useEffect(pump, [pump, want.width, want.height, want.depth, want.filter]);

  const isCurrent = useCallback((at: Opening) => store.current === at, []);
  const clearProblem = useCallback(() => latest.current.onProblem(filters.current.bad?.message ?? ""), []);
  return { at: store.current, isCurrent, retry, clearProblem };
}
