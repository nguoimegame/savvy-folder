// Reads ZIP files in slices so even large books only read the part being viewed.

const broken = () => new Error("Sách này bị hỏng hoặc không phải EPUB.");
/** Reject any entry decompressing larger than this so zip bombs cannot exhaust memory. */
const MOST = 64 * 1024 * 1024;

async function inflate(bytes) {
  const stream = new DecompressionStream("deflate-raw");
  const writer = stream.writable.getWriter();
  // Corrupt data also errors on the read side, so write-side errors need no separate handling.
  writer.write(bytes).catch(() => {});
  writer.close().catch(() => {});
  const reader = stream.readable.getReader();
  const parts = [];
  let size = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.length;
    if (size > MOST) throw broken();
    parts.push(value);
  }
  const out = new Uint8Array(size);
  let at = 0;
  for (const part of parts) {
    out.set(part, at);
    at += part.length;
  }
  return out;
}

/** `read(offset, len)` reads a slice of a `size`-byte ZIP file. Returns an entry-by-name reader. */
export async function openZip(read, size) {
  const tailAt = Math.max(0, size - 65_557);
  const tail = await read(tailAt, size - tailAt);
  const view = (bytes) => new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let end = tail.length - 22;
  while (end >= 0 && view(tail).getUint32(end, true) !== 0x06054b50) end--;
  if (end < 0) throw broken();
  const [length, start] = [view(tail).getUint32(end + 12, true), view(tail).getUint32(end + 16, true)];
  const directory = await read(start, length);
  const entries = new Map();
  const names = new TextDecoder();
  for (let at = 0; at + 46 <= directory.length; ) {
    const v = view(directory);
    if (v.getUint32(at, true) !== 0x02014b50) break;
    const [name, extra, comment] = [28, 30, 32].map((o) => v.getUint16(at + o, true));
    entries.set(names.decode(directory.subarray(at + 46, at + 46 + name)), {
      method: v.getUint16(at + 10, true),
      packed: v.getUint32(at + 20, true),
      offset: v.getUint32(at + 42, true),
    });
    at += 46 + name + extra + comment;
  }
  return async (name) => {
    const entry = entries.get(name);
    if (!entry) return null;
    const head = await read(entry.offset, 30);
    if (head.length < 30 || view(head).getUint32(0, true) !== 0x04034b50 || entry.packed > MOST) throw broken();
    const from = entry.offset + 30 + view(head).getUint16(26, true) + view(head).getUint16(28, true);
    const bytes = await read(from, entry.packed);
    if (entry.method === 0) return bytes;
    if (entry.method !== 8) throw broken();
    return inflate(bytes).catch(() => {
      throw broken();
    });
  };
}
