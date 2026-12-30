// Read the composite image at the end of Photoshop files (PSD and PSB), not individual layers.

const UNSUPPORTED = "Chưa đọc được kiểu ảnh Photoshop này.";
const CORRUPT = "File Photoshop bị hỏng hoặc bị cắt.";
const MAX_PIXELS = 100_000_000;

const BITMAP = 0;
const GRAYSCALE = 1;
const INDEXED = 2;
const RGB = 3;
const CMYK = 4;
const DUOTONE = 8;

const corrupt = () => new Error(CORRUPT);
const unsupported = () => new Error(UNSUPPORTED);

function readLength(view, offset, isPsb) {
  if (!isPsb) return view.getUint32(offset, false);
  return view.getUint32(offset, false) * 0x100000000 + view.getUint32(offset + 4, false);
}

/** Decompress one PackBits RLE scanline into `dst` (exactly `rowBytes` bytes). */
function unpackPackBits(src, pos, end, dst, rowBytes) {
  let out = 0;
  while (pos < end) {
    const n = src[pos++];
    if (n < 128) {
      const count = n + 1;
      if (pos + count > end || out + count > rowBytes) throw corrupt();
      for (let i = 0; i < count; i++) dst[out + i] = src[pos + i];
      pos += count;
      out += count;
    } else if (n > 128) {
      const count = 257 - n;
      if (pos >= end || out + count > rowBytes) throw corrupt();
      const value = src[pos++];
      for (let i = 0; i < count; i++) dst[out + i] = value;
      out += count;
    }
  }
  if (out !== rowBytes) throw corrupt();
}

/** Read the composite image from a PSD/PSB file into an RGBA buffer. */
export function readPsd(bytes) {
  if (!(bytes instanceof Uint8Array) || bytes.length < 26) throw corrupt();
  const len = bytes.length;
  const view = new DataView(bytes.buffer, bytes.byteOffset, len);

  // File header (26 bytes, big-endian): signature "8BPS", version, channels, height, width, depth,
  // color mode.
  if (view.getUint32(0, false) !== 0x38425053) throw corrupt();
  const version = view.getUint16(4, false);
  if (version !== 1 && version !== 2) throw corrupt();
  const isPsb = version === 2;
  const channels = view.getUint16(12, false);
  const height = view.getUint32(14, false);
  const width = view.getUint32(18, false);
  const depth = view.getUint16(22, false);
  const mode = view.getUint16(24, false);

  if (channels < 1 || channels > 56 || width === 0 || height === 0) throw corrupt();
  // The viewer maps this code to "Image is too large to preview.".
  if (width * height > MAX_PIXELS) throw new Error("big");

  let colorChannels;
  if (mode === BITMAP) {
    if (depth !== 1) throw unsupported();
    colorChannels = 1;
  } else if (mode === INDEXED) {
    if (depth !== 8) throw unsupported();
    colorChannels = 1;
  } else if (mode === GRAYSCALE || mode === DUOTONE) {
    if (depth !== 8 && depth !== 16) throw unsupported();
    colorChannels = 1;
  } else if (mode === RGB) {
    if (depth !== 8 && depth !== 16) throw unsupported();
    colorChannels = 3;
  } else if (mode === CMYK) {
    if (depth !== 8 && depth !== 16) throw unsupported();
    colorChannels = 4;
  } else {
    throw unsupported();
  }
  if (channels < colorChannels) throw corrupt();

  // Section 2: Color mode data (768-byte palette for Indexed mode).
  let offset = 26;
  if (offset + 4 > len) throw corrupt();
  const colorLen = view.getUint32(offset, false);
  offset += 4;
  if (colorLen > len - offset) throw corrupt();
  const paletteOffset = offset;
  if (mode === INDEXED && colorLen !== 768) throw corrupt();
  offset += colorLen;

  // Section 3: Image resources (skipped).
  if (offset + 4 > len) throw corrupt();
  const resourcesLen = view.getUint32(offset, false);
  offset += 4;
  if (resourcesLen > len - offset) throw corrupt();
  offset += resourcesLen;

  // Section 4: Layer and mask (only check the sign of the layer count to see if the composite has
  // an alpha channel).
  const lenSize = isPsb ? 8 : 4;
  if (offset + lenSize > len) throw corrupt();
  const layerMaskLen = readLength(view, offset, isPsb);
  offset += lenSize;
  if (layerMaskLen > len - offset) throw corrupt();
  let hasAlpha = false;
  if (layerMaskLen >= lenSize + 2) {
    const layerInfoLen = readLength(view, offset, isPsb);
    if (layerInfoLen >= 2 && layerInfoLen <= layerMaskLen - lenSize) {
      hasAlpha = view.getInt16(offset + lenSize, false) < 0;
    }
  }
  offset += layerMaskLen;

  // Section 5: Image data (composite image).
  if (offset + 2 > len) throw corrupt();
  const compression = view.getUint16(offset, false);
  offset += 2;
  if (compression !== 0 && compression !== 1) throw unsupported();

  const useAlpha = hasAlpha && mode !== BITMAP && mode !== INDEXED && channels > colorChannels;
  const neededChannels = colorChannels + (useAlpha ? 1 : 0);
  const rowBytes = depth === 1 ? (width + 7) >> 3 : depth === 16 ? width * 2 : width;
  const channelOffsets = new Float64Array(neededChannels);
  let tableOffset = 0;

  if (compression === 0) {
    const channelBytes = height * rowBytes;
    if (channels * channelBytes > len - offset) throw corrupt();
    for (let c = 0; c < neededChannels; c++) channelOffsets[c] = offset + c * channelBytes;
  } else {
    const countSize = isPsb ? 4 : 2;
    const tableBytes = height * channels * countSize;
    if (tableBytes > len - offset) throw corrupt();
    tableOffset = offset;
    const dataStart = offset + tableBytes;
    let totalPacked = 0;
    let tablePos = tableOffset;
    for (let c = 0; c < channels; c++) {
      if (c < neededChannels) channelOffsets[c] = dataStart + totalPacked;
      if (isPsb) {
        for (let y = 0; y < height; y++, tablePos += 4) totalPacked += view.getUint32(tablePos, false);
      } else {
        for (let y = 0; y < height; y++, tablePos += 2) totalPacked += view.getUint16(tablePos, false);
      }
      if (totalPacked > len - dataStart) throw corrupt();
    }
  }

  const data = new Uint8ClampedArray(width * height * 4);
  const rows = compression === 1
    ? Array.from({ length: neededChannels }, () => new Uint8Array(rowBytes))
    : null;
  const s0 = rows ? rows[0] : bytes;
  const s1 = rows ? rows[1] : bytes;
  const s2 = rows ? rows[2] : bytes;
  const s3 = rows ? rows[3] : bytes;
  const s4 = rows ? rows[4] : bytes;
  const step = depth === 16 ? 2 : 1;

  for (let y = 0; y < height; y++) {
    let o0 = 0;
    let o1 = 0;
    let o2 = 0;
    let o3 = 0;
    let o4 = 0;

    if (rows) {
      for (let c = 0; c < neededChannels; c++) {
        const idx = c * height + y;
        const packedLen = isPsb
          ? view.getUint32(tableOffset + idx * 4, false)
          : view.getUint16(tableOffset + idx * 2, false);
        const start = channelOffsets[c];
        unpackPackBits(bytes, start, start + packedLen, rows[c], rowBytes);
        channelOffsets[c] = start + packedLen;
      }
    } else {
      const rowOff = y * rowBytes;
      o0 = channelOffsets[0] + rowOff;
      if (neededChannels > 1) o1 = channelOffsets[1] + rowOff;
      if (neededChannels > 2) o2 = channelOffsets[2] + rowOff;
      if (neededChannels > 3) o3 = channelOffsets[3] + rowOff;
      if (neededChannels > 4) o4 = channelOffsets[4] + rowOff;
    }

    let d = y * width * 4;
    if (mode === RGB) {
      if (useAlpha) {
        for (let x = 0; x < width; x++, d += 4, o0 += step, o1 += step, o2 += step, o3 += step) {
          data[d] = s0[o0];
          data[d + 1] = s1[o1];
          data[d + 2] = s2[o2];
          data[d + 3] = s3[o3];
        }
      } else {
        for (let x = 0; x < width; x++, d += 4, o0 += step, o1 += step, o2 += step) {
          data[d] = s0[o0];
          data[d + 1] = s1[o1];
          data[d + 2] = s2[o2];
          data[d + 3] = 255;
        }
      }
    } else if (mode === GRAYSCALE || mode === DUOTONE) {
      if (useAlpha) {
        for (let x = 0; x < width; x++, d += 4, o0 += step, o1 += step) {
          const v = s0[o0];
          data[d] = v;
          data[d + 1] = v;
          data[d + 2] = v;
          data[d + 3] = s1[o1];
        }
      } else {
        for (let x = 0; x < width; x++, d += 4, o0 += step) {
          const v = s0[o0];
          data[d] = v;
          data[d + 1] = v;
          data[d + 2] = v;
          data[d + 3] = 255;
        }
      }
    } else if (mode === CMYK) {
      // Values in the file are inverted (255 means no ink): R = C * K / 255.
      if (useAlpha) {
        for (let x = 0; x < width; x++, d += 4, o0 += step, o1 += step, o2 += step, o3 += step, o4 += step) {
          const k = s3[o3];
          data[d] = (s0[o0] * k) / 255;
          data[d + 1] = (s1[o1] * k) / 255;
          data[d + 2] = (s2[o2] * k) / 255;
          data[d + 3] = s4[o4];
        }
      } else {
        for (let x = 0; x < width; x++, d += 4, o0 += step, o1 += step, o2 += step, o3 += step) {
          const k = s3[o3];
          data[d] = (s0[o0] * k) / 255;
          data[d + 1] = (s1[o1] * k) / 255;
          data[d + 2] = (s2[o2] * k) / 255;
          data[d + 3] = 255;
        }
      }
    } else if (mode === INDEXED) {
      for (let x = 0; x < width; x++, d += 4, o0++) {
        const index = s0[o0];
        data[d] = bytes[paletteOffset + index];
        data[d + 1] = bytes[paletteOffset + 256 + index];
        data[d + 2] = bytes[paletteOffset + 512 + index];
        data[d + 3] = 255;
      }
    } else {
      // 1-bit bitmap: bit 1 is black, bit 0 is white.
      for (let x = 0; x < width; x++, d += 4) {
        const v = (s0[o0 + (x >> 3)] & (0x80 >> (x & 7))) ? 0 : 255;
        data[d] = v;
        data[d + 1] = v;
        data[d + 2] = v;
        data[d + 3] = 255;
      }
    }
  }

  return { width, height, data };
}
