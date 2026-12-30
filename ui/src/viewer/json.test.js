/// Tests for the JSON and JSONL parser in the savvy-json viewer.
import { expect, it } from "vitest";
import { parseJson, parseLines } from "../../../extensions/savvy-json/parse.js";

it("giữ đúng thứ tự khóa số và giữ cả khóa trùng", () => {
  const { value, error } = parseJson('{"2": "hai", "1": "một", "2": "hai nữa"}');
  expect(error).toBeUndefined();
  expect(value).toEqual({
    type: "object",
    entries: [
      ["2", { type: "string", value: "hai" }],
      ["1", { type: "string", value: "một" }],
      ["2", { type: "string", value: "hai nữa" }],
    ],
  });
});

it("giữ nguyên chữ số dài hơn 2^53 và các kiểu giá trị cơ bản", () => {
  const { value, error } = parseJson('[12345678901234567890, -0.5e+2, true, false, null]');
  expect(error).toBeUndefined();
  expect(value).toEqual({
    type: "array",
    items: [
      { type: "number", text: "12345678901234567890" },
      { type: "number", text: "-0.5e+2" },
      { type: "boolean", value: true },
      { type: "boolean", value: false },
      { type: "null" },
    ],
  });
});

it("giải mã escape \\u00e1, cặp thay thế và các ký tự điều khiển", () => {
  const { value, error } = parseJson('"c\\u00e1 \\uD83D\\uDE00 \\"\\\\\\/\\b\\f\\n\\r\\t"');
  expect(error).toBeUndefined();
  expect(value).toEqual({ type: "string", value: 'cá 😀 "\\/\b\f\n\r\t' });
});

it("chấp nhận chú thích //, /* */, dấu phẩy thừa ở cuối và bỏ BOM", () => {
  const source = '\ufeff// đầu file\n{\n  /* chú thích */\n  "a": [1, 2,],\n  "b": "http://x /* giữ nguyên */",\n} // cuối\n';
  const { value, error } = parseJson(source);
  expect(error).toBeUndefined();
  expect(value).toEqual({
    type: "object",
    entries: [
      ["a", { type: "array", items: [{ type: "number", text: "1" }, { type: "number", text: "2" }] }],
      ["b", { type: "string", value: "http://x /* giữ nguyên */" }],
    ],
  });
});

it("báo đúng dòng và cột khi có lỗi cú pháp", () => {
  expect(parseJson('{\n  "a": 1,\n  "b": ]\n}')).toEqual({ value: undefined, error: { line: 3, column: 8 } });
  expect(parseJson('{"a": 01}')).toEqual({ value: undefined, error: { line: 1, column: 8 } });
  expect(parseJson('[1,,2]')).toEqual({ value: undefined, error: { line: 1, column: 4 } });
  expect(parseJson('{"a": 1} extra')).toEqual({ value: undefined, error: { line: 1, column: 10 } });
  expect(parseJson('')).toEqual({ value: undefined, error: { line: 1, column: 1 } });
});

it("file bị cắt giữa chừng (cut) trả về phần cây đã đọc và không báo lỗi", () => {
  // The trailing 3 might have more digits, so drop it.
  expect(parseJson('{"a": 1, "b": [2, 3', { cut: true })).toEqual({
    value: {
      type: "object",
      entries: [
        ["a", { type: "number", text: "1" }],
        ["b", { type: "array", items: [{ type: "number", text: "2" }] }],
      ],
    },
    error: undefined,
  });
  expect(parseJson('{"a": 1, "b":', { cut: true })).toEqual({
    value: { type: "object", entries: [["a", { type: "number", text: "1" }]] },
    error: undefined,
  });
  expect(parseJson('{"a": "dở dang', { cut: true })).toEqual({
    value: { type: "object", entries: [["a", { type: "string", value: "dở dang" }]] },
    error: undefined,
  });
  // A real error mid-file must still fail even when cut = true.
  expect(parseJson('{"a": @', { cut: true })).toEqual({ value: undefined, error: { line: 1, column: 7 } });
});

it("đọc được 100.000 tầng lồng nhau mà không tràn ngăn xếp", () => {
  const depth = 100_000;
  const nestedArray = parseJson("[".repeat(depth) + "1" + "]".repeat(depth));
  expect(nestedArray.error).toBeUndefined();
  let node = nestedArray.value;
  let levels = 0;
  while (node.type === "array") {
    levels++;
    node = node.items[0];
  }
  expect(levels).toBe(depth);
  expect(node).toEqual({ type: "number", text: "1" });

  const nestedObject = parseJson('{"a":'.repeat(depth) + "true" + "}".repeat(depth));
  expect(nestedObject.error).toBeUndefined();
  node = nestedObject.value;
  levels = 0;
  while (node.type === "object") {
    levels++;
    node = node.entries[0][1];
  }
  expect(levels).toBe(depth);
  expect(node).toEqual({ type: "boolean", value: true });
});

it("parseLines đọc từng dòng, báo đúng dòng lỗi và bỏ dòng cuối lỗi khi cut", () => {
  const ok = parseLines('\ufeff{"a": 1}\n\n[2, 3]\r\n"x"\n', { cut: false });
  expect(ok).toEqual({
    value: {
      type: "array",
      items: [
        { type: "object", entries: [["a", { type: "number", text: "1" }]] },
        { type: "array", items: [{ type: "number", text: "2" }, { type: "number", text: "3" }] },
        { type: "string", value: "x" },
      ],
    },
    error: undefined,
  });

  expect(parseLines('{"a": 1}\n\n{"b": @}\n{"c": 3}', { cut: false })).toEqual({
    value: undefined,
    error: { line: 3, column: 7 },
  });

  expect(parseLines('{"a": 1}\n{"b": 2}\n{"c": ', { cut: true })).toEqual({
    value: {
      type: "array",
      items: [
        { type: "object", entries: [["a", { type: "number", text: "1" }]] },
        { type: "object", entries: [["b", { type: "number", text: "2" }]] },
      ],
    },
    error: undefined,
  });

  // A malformed non-final line must still fail even when cut = true.
  expect(parseLines('{"a": 1}\n{lỗi}\n{"c": ', { cut: true })).toEqual({
    value: undefined,
    error: { line: 2, column: 2 },
  });
});
