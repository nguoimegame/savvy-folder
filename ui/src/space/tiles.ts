import type { IconName } from "../Icon";
import type { Tile } from "../ipc";
import { iconOf } from "../listing/kinds";

export type Arrow = "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown";

/** Coordinates are f32, so adjacent tiles can be off by about this much. */
const SLACK = 0.5;

/** Tile with room to draw and click. */
export const visible = (t: Tile): boolean => t.w > 0 && t.h > 0;

/**
 * `rest` and `free` tiles carry the containing folder's `id`: opening or deleting through one
 * affects the whole folder.
 */
export const isItem = (t: Tile): boolean => t.kind === "folder" || t.kind === "file";

/** Key identifying a tile across tilings of the same tree. */
export const keyOf = (t: Tile): string => `${t.kind}:${t.id}`;

/** Deepest tile containing this point. */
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
 * Next tile from `from` in the key direction, no deeper than `from`. Returns `from` if none;
 * returns the largest tile if there is no `from`.
 */
export function neighbour(tiles: Tile[], from: Tile | undefined, key: Arrow): Tile | undefined {
  const shown = tiles.filter(visible);
  if (!from) return shown.reduce<Tile | undefined>((a, t) => (a && a.w * a.h >= t.w * t.h ? a : t), undefined);
  const across = key === "ArrowLeft" || key === "ArrowRight";
  const forward = key === "ArrowRight" || key === "ArrowDown";
  /** Distance from `from`'s edge to `t` along the direction; negative if not on that side. */
  const gap = (t: Tile) => {
    const [a, b] = forward ? [from, t] : [t, from];
    return across ? b.x - (a.x + a.w) : b.y - (a.y + a.h);
  };
  /** Span where the two tiles face each other. */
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
  // If the neighbor is a folder, step into a child tile at the same depth as `from`.
  for (let inner = best; inner; ) {
    best = inner;
    const box: Tile = inner;
    inner = nearest(side.filter((t) => t.depth === box.depth + 1 && inside(t, box)));
  }
  return best ?? from;
}

const TOKENS: Partial<Record<IconName, string>> = { folder: "folder", image: "img", video: "vid", audio: "vid", doc: "doc", code: "doc", sheet: "sheet" };

/** Theme color token name for the tile background. */
export function tokenOf(tile: Tile): string {
  if (tile.kind === "rest") return "line";
  if (tile.kind === "free") return "surface";
  return TOKENS[iconOf({ kind: tile.kind, ext: tile.ext })] ?? "app";
}
