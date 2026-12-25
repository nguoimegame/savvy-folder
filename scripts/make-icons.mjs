// Vẽ biểu tượng thư mục đơn giản: src-tauri/icons/icon.ico và drag.png.
import { writeFileSync } from "node:fs";
import { crc32, deflateSync } from "node:zlib";

function png(size) {
  const raw = Buffer.alloc((size * 4 + 1) * size);
  const u = size / 32;
  const inside = (x, y, x0, y0, x1, y1) => x >= x0 * u && x < x1 * u && y >= y0 * u && y < y1 * u;
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const body = inside(x, y, 3, 10, 29, 27);
      const tab = inside(x, y, 3, 6, 15, 10);
      const color = body ? [0x0f, 0x6b, 0x54, 255] : tab ? [0xd9, 0x9a, 0x2b, 255] : [0, 0, 0, 0];
      raw.set(color, y * (size * 4 + 1) + 1 + x * 4);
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

const big = png(256);
const ico = Buffer.alloc(22);
ico.writeUInt16LE(1, 2);
ico.writeUInt16LE(1, 4);
ico.writeUInt16LE(1, 10);
ico.writeUInt16LE(32, 12);
ico.writeUInt32LE(big.length, 14);
ico.writeUInt32LE(22, 18);
writeFileSync("src-tauri/icons/icon.ico", Buffer.concat([ico, big]));
writeFileSync("src-tauri/icons/drag.png", png(64));
