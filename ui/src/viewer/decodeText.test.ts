import { expect, it } from "vitest";
import { decodeText } from "../../../extensions/_sdk/sfe-viewer.js";

const bytes = (...list: number[]) => new Uint8Array(list);
const utf8 = new TextEncoder().encode("Đà Lạt");

it("đọc UTF-8, có hay không có BOM", () => {
  expect(decodeText(utf8, false)).toBe("Đà Lạt");
  expect(decodeText(bytes(0xef, 0xbb, 0xbf, ...utf8), false)).toBe("Đà Lạt");
});

it("đọc UTF-16 có BOM", () => {
  expect(decodeText(bytes(0xff, 0xfe, 0x10, 0x01, 0x61, 0x00), false)).toBe("Đa");
  expect(decodeText(bytes(0xfe, 0xff, 0x01, 0x10, 0x00, 0x61), false)).toBe("Đa");
});

it("không phải UTF-8 thì đọc theo windows-1258", () => {
  expect(decodeText(bytes(0xd0, 0x61), false)).toBe("Đa");
});

it("file bị cắt giữa một chữ vẫn là UTF-8", () => {
  expect(decodeText(utf8.slice(0, utf8.length - 2), true)).toBe("Đà L");
});
