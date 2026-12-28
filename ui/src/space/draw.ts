import { tm } from "../i18n";
import type { Tile } from "../ipc";
import { formatSize } from "../listing/format";
import { isItem, keyOf, tokenOf, visible } from "./tiles";

interface Scene {
  tiles: Tile[];
  /** Khóa của ô đang chọn. */
  picked?: string;
  /** Khóa của các ô đang nháy. */
  lit: ReadonlySet<string>;
  width: number;
  height: number;
  /** Số điểm ảnh thật trên mỗi px. */
  scale: number;
}

const TINT = 0.3;
/** Ô hẹp hơn chừng này không ghi chữ. */
const TEXT_FROM = 40;
const LINE = 18;
const MARGIN = 5;
const HATCH = 8;

/** `text` cắt vừa `room` px, thêm "…" nếu phải cắt. */
function fit(ctx: CanvasRenderingContext2D, text: string, room: number): string {
  if (ctx.measureText(text).width <= room) return text;
  let [low, high] = [0, text.length];
  while (low < high) {
    const mid = Math.ceil((low + high) / 2);
    if (ctx.measureText(`${text.slice(0, mid)}…`).width <= room) low = mid;
    else high = mid - 1;
  }
  // Không cắt đôi một ký tự ngoài BMP, ví dụ emoji.
  const cut = text.slice(0, low).replace(/[\uD800-\uDBFF]$/, "");
  return cut && `${cut}…`;
}

/** Gạch chéo cả ô, đủ nhạt để đọc được tên đè lên trên. */
function hatch(ctx: CanvasRenderingContext2D, { x, y, w, h }: Tile) {
  ctx.save();
  ctx.beginPath();
  ctx.rect(x, y, w, h);
  ctx.clip();
  ctx.beginPath();
  for (let at = HATCH; at < w + h; at += HATCH) {
    ctx.moveTo(x + at, y);
    ctx.lineTo(x + at - h, y + h);
  }
  ctx.globalAlpha = 0.45;
  ctx.stroke();
  ctx.restore();
}

function label(ctx: CanvasRenderingContext2D, tile: Tile) {
  if (tile.w < TEXT_FROM || tile.h < LINE) return;
  const { x, y, w, h } = tile;
  const room = w - 2 * MARGIN;
  const raw = isItem(tile) ? tile.name : tm(tile.name);
  const name = fit(ctx, raw, room);
  ctx.fillText(name, x + MARGIN, y + LINE / 2);
  if (name !== raw) return;
  const size = formatSize(tile.size);
  const wide = ctx.measureText(size).width;
  // Dưới nhãn của thư mục là các ô con, nên dung lượng nằm cùng dòng với tên.
  if (tile.kind === "folder") {
    const at = ctx.measureText(name).width + 8;
    if (at + wide <= room) ctx.fillText(size, x + MARGIN + at, y + LINE / 2);
  } else if (h >= 2 * LINE && wide <= room) ctx.fillText(size, x + MARGIN, y + LINE * 1.5);
}

export function draw(canvas: HTMLCanvasElement, { tiles, picked, lit, width, height, scale }: Scene): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  const [w, h] = [Math.round(width * scale), Math.round(height * scale)];
  // Gán lại kích thước là cấp lại bộ nhớ, nên chỉ làm khi đổi.
  if (canvas.width !== w) canvas.width = w;
  if (canvas.height !== h) canvas.height = h;
  const style = getComputedStyle(canvas);
  const colours = new Map<string, string>();
  const colour = (token: string) => {
    let value = colours.get(token);
    if (value === undefined) colours.set(token, (value = style.getPropertyValue(`--${token}`).trim()));
    return value;
  };
  ctx.setTransform(scale, 0, 0, scale, 0, 0);
  ctx.clearRect(0, 0, width, height);
  ctx.font = `12px ${style.fontFamily}`;
  ctx.textBaseline = "middle";
  ctx.lineWidth = 1;

  // Ô cha đứng trước ô con, nên ô con đè lên.
  const shown = tiles.filter(visible);
  for (const tile of shown) {
    ctx.fillStyle = colour("surface");
    ctx.fillRect(tile.x, tile.y, tile.w, tile.h);
    ctx.globalAlpha = TINT;
    ctx.fillStyle = colour(tokenOf(tile));
    ctx.fillRect(tile.x, tile.y, tile.w, tile.h);
    ctx.globalAlpha = 1;
    if (tile.unreadable) {
      ctx.strokeStyle = colour("mute");
      hatch(ctx, tile);
    }
    ctx.strokeStyle = colour("line");
    if (tile.w > 2 && tile.h > 2) ctx.strokeRect(tile.x + 0.5, tile.y + 0.5, tile.w - 1, tile.h - 1);
    ctx.fillStyle = colour("ink");
    label(ctx, tile);
  }

  ctx.strokeStyle = colour("acc");
  ctx.lineWidth = 2;
  for (const tile of shown) {
    const key = keyOf(tile);
    if (key === picked || lit.has(key)) ctx.strokeRect(tile.x + 1, tile.y + 1, Math.max(0, tile.w - 2), Math.max(0, tile.h - 2));
  }
}
