// Draw the folder icon composed of space map tiles: src-tauri/icons/icon.ico (multi-size) and
// drag.png.
import { writeFileSync } from "node:fs";
import { crc32, deflateSync } from "node:zlib";

// Drawn on a 256-unit canvas. Each color is a top/bottom gradient pair.
const GREEN = [[0x3c, 0xc2, 0x99], [0x15, 0x85, 0x67]];
const AMBER = [[0xf6, 0xc4, 0x62], [0xdf, 0x9f, 0x2e]];
const MINT = [[0x8a, 0xe3, 0xc3], [0x8a, 0xe3, 0xc3]];
const BLUE = [[0x5b, 0x93, 0xe0], [0x5b, 0x93, 0xe0]];
const ROUND = 24;

// Rounded rectangle.
function rounded(x, y, x0, y0, x1, y1) {
  if (x < x0 || x >= x1 || y < y0 || y >= y1) return false;
  const dx = Math.max(x0 + ROUND - x, x - (x1 - ROUND), 0);
  const dy = Math.max(y0 + ROUND - y, y - (y1 - ROUND), 0);
  return dx * dx + dy * dy <= ROUND * ROUND;
}

function png(size) {
  const unit = 256 / size;
  // Align gaps and tile edges to pixel boundaries so small sizes stay sharp.
  const snap = (v) => Math.round(v / unit) * unit;
  const TOP = snap(32), SHOULDER = snap(62), BOTTOM = snap(224), LEFT = snap(12), RIGHT = 256 - LEFT;
  const gap = Math.max(1, Math.round(10 / unit)) * unit;
  const column = snap(140), row = snap(146);
  const right = column + gap, below = row + gap;
  // At 24 px and below, merge the bottom two tiles into one.
  const split = size > 24 ? snap((right + RIGHT - gap) / 2) : Infinity;

  // Folder silhouette: body plus a tab with a slanted right edge.
  function folder(x, y) {
    if (rounded(x, y, LEFT, SHOULDER, RIGHT, BOTTOM)) return true;
    if (y >= SHOULDER + ROUND) return false;
    return rounded(x, y, LEFT, TOP, 130, BOTTOM) && x < 94 + (y - TOP);
  }

  function colorAt(x, y) {
    if (!folder(x, y)) return null;
    const block =
      x < column ? [GREEN, TOP, BOTTOM]
      : x < right ? null
      : y < row ? [AMBER, SHOULDER, row]
      : y < below ? null
      : x < split ? [MINT, below, BOTTOM]
      : x < split + gap ? null
      : [BLUE, below, BOTTOM];
    if (!block) return null;
    const [[from, to], y0, y1] = block;
    const t = (y - y0) / (y1 - y0);
    return from.map((c, i) => c + (to[i] - c) * t);
  }

  const SAMPLES = 8;
  const raw = Buffer.alloc((size * 4 + 1) * size);
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const sum = [0, 0, 0];
      let hits = 0;
      for (let s = 0; s < SAMPLES * SAMPLES; s++) {
        const color = colorAt((x + ((s % SAMPLES) + 0.5) / SAMPLES) * unit, (y + (Math.floor(s / SAMPLES) + 0.5) / SAMPLES) * unit);
        if (!color) continue;
        hits++;
        color.forEach((c, i) => (sum[i] += c));
      }
      if (hits) raw.set([...sum.map((c) => Math.round(c / hits)), Math.round((hits / SAMPLES ** 2) * 255)], y * (size * 4 + 1) + 1 + x * 4);
    }
  }
  const chunk = (type, data) => {
    const body = Buffer.concat([Buffer.from(type), data]);
    const out = Buffer.alloc(body.length + 8);
    out.writeUInt32BE(data.length, 0);
    body.copy(out, 4);
    out.writeUInt32BE(crc32(body), out.length - 4);
    return out;
  };
  const header = Buffer.alloc(13);
  header.writeUInt32BE(size, 0);
  header.writeUInt32BE(size, 4);
  header.set([8, 6, 0, 0, 0], 8);
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", header), chunk("IDAT", deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]);
}

const images = [16, 20, 24, 32, 40, 48, 64, 128, 256].map((size) => ({ size, data: png(size) }));
const head = Buffer.alloc(6 + 16 * images.length);
head.writeUInt16LE(1, 2);
head.writeUInt16LE(images.length, 4);
let offset = head.length;
images.forEach(({ size, data }, i) => {
  const at = 6 + 16 * i;
  head.set([size % 256, size % 256], at); // 0 means 256
  head.writeUInt16LE(1, at + 4);
  head.writeUInt16LE(32, at + 6);
  head.writeUInt32LE(data.length, at + 8);
  head.writeUInt32LE(offset, at + 12);
  offset += data.length;
});
writeFileSync("src-tauri/icons/icon.ico", Buffer.concat([head, ...images.map((image) => image.data)]));
writeFileSync("src-tauri/icons/drag.png", png(64));
