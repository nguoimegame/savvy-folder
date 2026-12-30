// Test the PSD/PSB composite image reader using sample files built in memory.
import { expect, it } from "vitest";
import { readPsd } from "../../../extensions/savvy-photo/psd.js";

function concat(...parts) {
  const total = parts.reduce((sum, part) => sum + part.length, 0);
  const out = new Uint8Array(total);
  let offset = 0;
  for (const part of parts) {
    out.set(part, offset);
    offset += part.length;
  }
  return out;
}

const u16 = (v) => new Uint8Array([(v >> 8) & 0xff, v & 0xff]);
const i16 = (v) => u16(v & 0xffff);
const u32 = (v) => new Uint8Array([(v >>> 24) & 0xff, (v >>> 16) & 0xff, (v >>> 8) & 0xff, v & 0xff]);
const u64 = (v) => concat(u32(Math.floor(v / 0x100000000)), u32(v >>> 0));

/** Build a sample PSD or PSB file in memory. */
function buildPsd({
  version = 1,
  width,
  height,
  depth = 8,
  mode = 3,
  channels,
  colorData = new Uint8Array(0),
  resources = new Uint8Array(0),
  layerCount = null,
  compression = 0,
  channelData = [],
  rleRows = [],
}) {
  const isPsb = version === 2;
  const count = channels ?? (compression === 1 ? rleRows.length / height : channelData.length);
  const lenField = isPsb ? u64 : u32;
  const header = concat(
    new Uint8Array([0x38, 0x42, 0x50, 0x53]),
    u16(version),
    new Uint8Array(6),
    u16(count),
    u32(height),
    u32(width),
    u16(depth),
    u16(mode),
  );
  const layerBody = layerCount === null ? new Uint8Array(0) : concat(lenField(2), i16(layerCount));
  const imageBody = compression === 1
    ? concat(u16(1), ...rleRows.map((row) => (isPsb ? u32(row.length) : u16(row.length))), ...rleRows)
    : concat(u16(compression), ...channelData);
  return concat(
    header,
    u32(colorData.length),
    colorData,
    u32(resources.length),
    resources,
    lenField(layerBody.length),
    layerBody,
    imageBody,
  );
}

it("PSD: đọc RGB thô 8 bit và chịu được mảng con có byteOffset", () => {
  const raw = buildPsd({
    width: 2,
    height: 2,
    mode: 3,
    channelData: [
      new Uint8Array([255, 0, 0, 12]),
      new Uint8Array([0, 255, 0, 34]),
      new Uint8Array([0, 0, 255, 56]),
    ],
  });
  const padded = concat(new Uint8Array([9, 9, 9, 9]), raw);
  const result = readPsd(padded.subarray(4));
  expect(result.width).toBe(2);
  expect(result.height).toBe(2);
  expect(result.data).toBeInstanceOf(Uint8ClampedArray);
  expect([...result.data]).toEqual([
    255, 0, 0, 255, 0, 255, 0, 255,
    0, 0, 255, 255, 12, 34, 56, 255,
  ]);
});

it("PSD: giải nén RGB RLE gồm cả đoạn lặp, đoạn chép và byte bỏ qua 0x80", () => {
  const bytes = buildPsd({
    width: 5,
    height: 2,
    mode: 3,
    compression: 1,
    rleRows: [
      // R channel: [10, 10, 10, 20, 30] and [40, 50, 60, 60, 60]
      new Uint8Array([0xfe, 10, 1, 20, 30]),
      new Uint8Array([1, 40, 50, 0x80, 0xfe, 60]),
      // G channel: [100, 100, 100, 100, 100] and [1, 2, 3, 4, 5]
      new Uint8Array([0xfc, 100]),
      new Uint8Array([4, 1, 2, 3, 4, 5]),
      // B channel: [200, 201, 202, 202, 202] and [7, 7, 8, 9, 9]
      new Uint8Array([1, 200, 201, 0xfe, 202]),
      new Uint8Array([0xff, 7, 0, 8, 0xff, 9]),
    ],
  });
  expect([...readPsd(bytes).data]).toEqual([
    10, 100, 200, 255, 10, 100, 201, 255, 10, 100, 202, 255, 20, 100, 202, 255, 30, 100, 202, 255,
    40, 1, 7, 255, 50, 2, 7, 255, 60, 3, 8, 255, 60, 4, 9, 255, 60, 5, 9, 255,
  ]);
});

it("PSD: đổi CMYK trắng, đen và màu mực đảo sang RGB", () => {
  const bytes = buildPsd({
    width: 4,
    height: 1,
    mode: 4,
    channelData: [
      new Uint8Array([255, 255, 0, 128]),
      new Uint8Array([255, 255, 255, 255]),
      new Uint8Array([255, 255, 255, 0]),
      new Uint8Array([255, 0, 255, 128]),
    ],
  });
  expect([...readPsd(bytes).data]).toEqual([
    255, 255, 255, 255,
    0, 0, 0, 255,
    0, 255, 255, 255,
    64, 128, 0, 255,
  ]);
});

it("PSD: đọc ảnh xám 16 bit (lấy byte cao), Duotone và Bitmap 1 bit", () => {
  const gray16 = buildPsd({
    width: 3,
    height: 1,
    mode: 1,
    depth: 16,
    channelData: [new Uint8Array([0x00, 0xff, 0x80, 0x12, 0xff, 0x00])],
  });
  expect([...readPsd(gray16).data]).toEqual([
    0, 0, 0, 255,
    128, 128, 128, 255,
    255, 255, 255, 255,
  ]);

  const duotone = buildPsd({
    width: 2,
    height: 1,
    mode: 8,
    colorData: new Uint8Array([1, 2, 3, 4]),
    channelData: [new Uint8Array([25, 200])],
  });
  expect([...readPsd(duotone).data]).toEqual([25, 25, 25, 255, 200, 200, 200, 255]);

  // 9 pixels wide = 2 bytes per row; bit 1 is black, bit 0 is white.
  const bitmap = buildPsd({
    width: 9,
    height: 1,
    mode: 0,
    depth: 1,
    channelData: [new Uint8Array([0xa1, 0x80])],
  });
  const pixels = [...readPsd(bitmap).data];
  expect(pixels.slice(0, 12)).toEqual([0, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0, 255]);
  expect(pixels.slice(28, 36)).toEqual([0, 0, 0, 255, 0, 0, 0, 255]);
});

it("PSD: đọc ảnh Indexed từ bảng màu 768 byte xếp phẳng R, G, B", () => {
  const palette = new Uint8Array(768);
  palette[0] = 10;
  palette[256] = 20;
  palette[512] = 30;
  palette[42] = 200;
  palette[256 + 42] = 150;
  palette[512 + 42] = 100;
  palette[255] = 1;
  palette[511] = 2;
  palette[767] = 3;

  const bytes = buildPsd({
    width: 3,
    height: 1,
    mode: 2,
    colorData: palette,
    channelData: [new Uint8Array([0, 42, 255])],
  });
  expect([...readPsd(bytes).data]).toEqual([
    10, 20, 30, 255,
    200, 150, 100, 255,
    1, 2, 3, 255,
  ]);
});

it("PSD: chỉ lấy kênh alpha khi số lớp âm, còn lại đặt alpha 255 và bỏ kênh thừa", () => {
  const rgba = [
    new Uint8Array([10]),
    new Uint8Array([20]),
    new Uint8Array([30]),
    new Uint8Array([128]),
  ];
  expect([...readPsd(buildPsd({ width: 1, height: 1, mode: 3, layerCount: -2, channelData: rgba })).data]).toEqual([10, 20, 30, 128]);
  expect([...readPsd(buildPsd({ width: 1, height: 1, mode: 3, layerCount: 2, channelData: rgba })).data]).toEqual([10, 20, 30, 255]);
  expect([...readPsd(buildPsd({ width: 1, height: 1, mode: 3, layerCount: null, channelData: rgba })).data]).toEqual([10, 20, 30, 255]);

  // 5-channel RGB with negative layer count: channel 4 is alpha, channel 5 is ignored.
  const extra = [...rgba, new Uint8Array([99])];
  expect([...readPsd(buildPsd({ width: 1, height: 1, mode: 3, layerCount: -1, channelData: extra })).data]).toEqual([10, 20, 30, 128]);

  // 2-channel grayscale: channel 2 is alpha only when layer count is negative.
  const grayA = [new Uint8Array([90]), new Uint8Array([45])];
  expect([...readPsd(buildPsd({ width: 1, height: 1, mode: 1, layerCount: -1, channelData: grayA })).data]).toEqual([90, 90, 90, 45]);
  expect([...readPsd(buildPsd({ width: 1, height: 1, mode: 1, layerCount: 1, channelData: grayA })).data]).toEqual([90, 90, 90, 255]);
});

it("PSB: đọc version 2 với độ dài layer 8 byte và bảng độ dài dòng RLE 4 byte", () => {
  const rleRows = [
    new Uint8Array([0xfe, 11]),
    new Uint8Array([2, 12, 13, 14]),
    new Uint8Array([0xfe, 21]),
    new Uint8Array([0xfe, 22]),
    new Uint8Array([0xfe, 31]),
    new Uint8Array([0xfe, 32]),
    new Uint8Array([0xfe, 41]),
    new Uint8Array([2, 42, 43, 44]),
  ];
  const psbAlpha = buildPsd({
    version: 2,
    width: 3,
    height: 2,
    mode: 3,
    compression: 1,
    resources: new Uint8Array([1, 2, 3, 4]),
    layerCount: -3,
    rleRows,
  });
  expect([...readPsd(psbAlpha).data]).toEqual([
    11, 21, 31, 41, 11, 21, 31, 41, 11, 21, 31, 41,
    12, 22, 32, 42, 13, 22, 32, 43, 14, 22, 32, 44,
  ]);

  const psbOpaque = buildPsd({
    version: 2,
    width: 3,
    height: 2,
    mode: 3,
    compression: 1,
    layerCount: 3,
    rleRows,
  });
  expect([...readPsd(psbOpaque).data]).toEqual([
    11, 21, 31, 255, 11, 21, 31, 255, 11, 21, 31, 255,
    12, 22, 32, 255, 13, 22, 32, 255, 14, 22, 32, 255,
  ]);
});

it("PSD: file bị cắt, sai chữ ký, RLE hỏng và mode Lab báo đúng lỗi", () => {
  const corruptMsg = "File Photoshop bị hỏng hoặc bị cắt.";
  const unsupportedMsg = "Chưa đọc được kiểu ảnh Photoshop này.";

  const validRaw = buildPsd({
    width: 2,
    height: 1,
    mode: 3,
    channelData: [new Uint8Array([1, 2]), new Uint8Array([3, 4]), new Uint8Array([5, 6])],
  });
  expect(() => readPsd(validRaw.subarray(0, validRaw.length - 1))).toThrow(corruptMsg);
  expect(() => readPsd(new Uint8Array(10))).toThrow(corruptMsg);

  const badSig = new Uint8Array(validRaw);
  badSig[3] = 0x58;
  expect(() => readPsd(badSig)).toThrow(corruptMsg);

  const tooBig = buildPsd({ width: 20_000, height: 10_000, mode: 1, channels: 1 });
  expect(() => readPsd(tooBig)).toThrow("big");

  const badRleShort = buildPsd({
    width: 3,
    height: 1,
    mode: 1,
    compression: 1,
    rleRows: [new Uint8Array([0xfe])],
  });
  expect(() => readPsd(badRleShort)).toThrow(corruptMsg);

  const badRleOverflow = buildPsd({
    width: 2,
    height: 1,
    mode: 1,
    compression: 1,
    rleRows: [new Uint8Array([0xfe, 7])],
  });
  expect(() => readPsd(badRleOverflow)).toThrow(corruptMsg);

  const lab = buildPsd({
    width: 1,
    height: 1,
    mode: 9,
    channelData: [new Uint8Array([0]), new Uint8Array([0]), new Uint8Array([0])],
  });
  expect(() => readPsd(lab)).toThrow(unsupportedMsg);

  const depth32 = buildPsd({
    width: 1,
    height: 1,
    mode: 3,
    depth: 32,
    channels: 3,
  });
  expect(() => readPsd(depth32)).toThrow(unsupportedMsg);

  const zip = buildPsd({
    width: 1,
    height: 1,
    mode: 3,
    compression: 2,
    channels: 3,
  });
  expect(() => readPsd(zip)).toThrow(unsupportedMsg);
});
