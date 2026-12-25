import type { IconName } from "../Icon";
import type { Tile } from "../ipc";
import { iconOf } from "../listing/kinds";

export type Arrow = "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown";

/** Tọa độ là f32 nên hai ô kề nhau có thể lệch nhau chừng này. */
const SLACK = 0.5;

/** Ô có chỗ để vẽ và để bấm. */
export const visible = (t: Tile): boolean => t.w > 0 && t.h > 0;

/** Ô `rest`, `free` mang `id` của thư mục chứa: mở hay xóa qua nó là đụng tới cả thư mục. */
export const isItem = (t: Tile): boolean => t.kind === "folder" || t.kind === "file";

/** Khóa nhận ra một ô qua các lần chia ô của cùng một cây. */
export const keyOf = (t: Tile): string => `${t.kind}:${t.id}`;

/** Ô sâu nhất chứa điểm này. */
export function hit(tiles: Tile[], x: number, y: number): Tile | undefined {
  let best: Tile | undefined;
  for (const t of tiles) {
    if (x >= t.x && y >= t.y && x < t.x + t.w && y < t.y + t.h && t.depth > (best?.depth ?? 0)) best = t;
  }
  return best;
}

const inside = (t: Tile, box: Tile) =>
  t.x >= box.x - SLACK && t.y >= box.y - SLACK && t.x + t.w <= box.x + box.w + SLACK && t.y + t.h <= box.y + box.h + SLACK;

/**
 * Ô kế bên `from` theo hướng phím, không sâu hơn `from`. Hết ô thì trả lại `from`; chưa có `from`
 * thì trả ô lớn nhất.
 */
export function neighbour(tiles: Tile[], from: Tile | undefined, key: Arrow): Tile | undefined {
  const shown = tiles.filter(visible);
  if (!from) return shown.reduce<Tile | undefined>((a, t) => (a && a.w * a.h >= t.w * t.h ? a : t), undefined);
  const across = key === "ArrowLeft" || key === "ArrowRight";
  const forward = key === "ArrowRight" || key === "ArrowDown";
  /** Khoảng từ mép `from` tới `t` theo hướng đi; âm là không nằm về phía đó. */
  const gap = (t: Tile) => {
    const [a, b] = forward ? [from, t] : [t, from];
    return across ? b.x - (a.x + a.w) : b.y - (a.y + a.h);
  };
  /** Đoạn hai ô đối diện nhau. */
  const shared = (t: Tile) =>
    across ? Math.min(t.y + t.h, from.y + from.h) - Math.max(t.y, from.y) : Math.min(t.x + t.w, from.x + from.w) - Math.max(t.x, from.x);
  const side = shown.filter((t) => t !== from && t.depth <= from.depth && gap(t) >= -SLACK && shared(t) > 0);
  const nearest = (list: Tile[]) =>
    list.reduce<Tile | undefined>((a, t) => {
      if (!a) return t;
      const closer = gap(a) - gap(t);
      return closer > SLACK || (closer >= -SLACK && shared(t) > shared(a)) ? t : a;
    }, undefined);
  let best = nearest(side);
  // Kề bên là một thư mục thì đi tiếp vào ô con cùng cấp với `from`.
  for (let inner = best; inner; ) {
    best = inner;
    const box: Tile = inner;
    inner = nearest(side.filter((t) => t.depth === box.depth + 1 && inside(t, box)));
  }
  return best ?? from;
}

const TOKENS: Partial<Record<IconName, string>> = { folder: "folder", image: "img", video: "vid", audio: "vid", doc: "doc", code: "doc", sheet: "sheet" };

/** Tên token màu của theme cho nền ô. */
export function tokenOf(tile: Tile): string {
  if (tile.kind === "rest") return "line";
  if (tile.kind === "free") return "surface";
  return TOKENS[iconOf({ kind: tile.kind, ext: tile.ext })] ?? "app";
}
