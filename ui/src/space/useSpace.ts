import { useCallback, useEffect, useReducer, useRef } from "react";
import type { Ipc, SfeError, SpaceEvent, Tile, TileMap, TileRequest } from "../ipc";
import { keyOf } from "./tiles";

export interface Want {
  width: number;
  height: number;
  depth: number;
  filter: string;
}

/** Bản đồ đang vẽ, cùng câu hỏi đã sinh ra nó. */
export interface Painted extends TileMap {
  asked: TileRequest;
  /** Khóa của các ô vừa đổi vì file thay đổi. */
  lit: ReadonlySet<string>;
}

/** Một lần mở. Đổi thư mục hay F5 là một lần mở khác, và mọi câu trả lời của lần cũ bị bỏ. */
export interface Opening {
  session?: number;
  focus: number;
  scannedMs: number | null;
  gap: boolean;
  phase: "scanning" | "done" | "stopped";
  /** Phiên bản mới nhất của cây mà các sự kiện đã nói tới. */
  version: number;
  files: number;
  bytes: number;
  unreadable: number;
  stale: boolean;
  /** Phiên bản của `changed` mới nhất mà bản đồ chưa vẽ tới; 0 là không có. */
  changed: number;
  /** Có lỗi thì lần mở này kết thúc: không hỏi, không nhận gì nữa. */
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

/** Các ô mới hoặc đổi cỡ so với `before`. */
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

export interface SpaceApi {
  /** Lần mở hiện tại. */
  at: Opening;
  /** `at` lấy lúc trước có còn là lần mở hiện tại không. */
  isCurrent(at: Opening): boolean;
  /** Quét lại từ đầu. */
  retry(): void;
  /** Báo là lỗi trước đã hết. Bộ lọc trong ô còn sai thì lỗi của nó hiện lại. */
  clearProblem(): void;
}

export function useSpace(ipc: Ipc, path: string, reload: number, want: Want, onProblem: (message: string) => void): SpaceApi {
  const [nonce, retry] = useReducer((n: number) => n + 1, 0);
  const [, redraw] = useReducer((n: number) => n + 1, 0);
  const store = useRef<Opening>(undefined!);
  store.current ??= fresh();
  const latest = useRef({ ipc, want, onProblem });
  latest.current = { ipc, want, onProblem };
  /** Đang chờ câu trả lời, hoặc đang nghỉ sau nó. */
  const busy = useRef(false);
  const rest = useRef<ReturnType<typeof setTimeout>>(undefined);
  // Bộ lọc sai thì vẽ tiếp bằng bộ lọc đúng gần nhất.
  const filters = useRef<{ good: string; bad?: { text: string; message: string } }>({ good: "" });

  /** Hỏi các ô nếu bản đồ đang vẽ chưa đúng ý. Mỗi lúc chỉ một câu hỏi: Rust giữ khóa cây khi
   * chia ô, làm luồng quét phải chờ, nên sau mỗi câu trả lời nghỉ ít nhất bằng thời gian đã tốn. */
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
          // Câu trả lời có trước `changed` thì cái nháy còn chờ câu sau.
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
    // Chỉ F5 và Thử lại mới bỏ kết quả đã quét; đổi thư mục thì dùng lại nếu được.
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
        // `changed` không đổi giai đoạn: cây đã dừng vẫn là đã dừng.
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

  // Mỗi lần đóng làm kết quả quét bị coi là có thể sót thay đổi, nên chỉ đóng khi rời Bản đồ.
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
