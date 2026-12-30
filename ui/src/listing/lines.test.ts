import { expect, it } from "vitest";
import { lines } from "./lines";

it("không nhóm thì chỉ chia cột", () => {
  const l = lines(10, 4);
  expect(l.count).toBe(3);
  expect(l.at(2)).toEqual({ start: 8, n: 2 });
  expect(l.lineOf(9)).toBe(2);
  expect(l.move(3, 2)).toBe(9);
});

it("mỗi nhóm có tiêu đề và bắt đầu hàng mới", () => {
  const l = lines(7, 4, [{ label: "a", count: 5 }, { label: "b", count: 2 }]);
  expect(l.count).toBe(5);
  expect(l.at(0).header?.label).toBe("a");
  expect(l.at(3)).toEqual({ header: { label: "b", count: 2 }, start: 5, n: 0 });
  expect(l.lineOf(5)).toBe(4);
  // Moving down from the last column of a ragged row lands on the nearest item, skipping headers.
  expect(l.move(3, 1)).toBe(4);
  expect(l.move(4, 1)).toBe(5);
  expect(l.move(6, -1)).toBe(4);
  expect(l.move(0, -1)).toBe(0);
});

it("nhóm không khớp số mục thì bỏ", () => {
  expect(lines(3, 1, [{ label: "a", count: 9 }]).count).toBe(3);
});
