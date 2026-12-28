import { expect, it } from "vitest";
import { planNames, type RenameRule } from "./renamePlan";

const items = [
  { id: 1, name: "IMG_001.JPG", folder: false, modifiedMs: Date.UTC(2026, 0, 5, 12) },
  { id: 2, name: "IMG_002.JPG", folder: false, modifiedMs: Date.UTC(2026, 1, 6, 12) },
  { id: 3, name: "IMG.backup", folder: true, modifiedMs: Date.UTC(2026, 1, 6, 12) },
];
const rule = (change: Partial<RenameRule>): RenameRule => ({ pattern: "{name}", find: "", replace: "", regex: false, start: 1, letters: "keep", ...change });
const names = (change: Partial<RenameRule>) => planNames(items, rule(change)).names;

it("tìm và thay, giữ đuôi của file; tên thư mục không có đuôi", () => {
  expect(names({ find: "img", replace: "anh" })).toEqual(["anh_001.JPG", "anh_002.JPG", "anh.backup"]);
});

it("mẫu có số thứ tự đệm 0 và ngày sửa", () => {
  expect(names({ pattern: "{date} ({nn})", start: 9 })).toEqual(["2026-01-05 (09).JPG", "2026-02-06 (10).JPG", "2026-02-06 (11)"]);
});

it("regex dùng được nhóm, viết sai thì báo lỗi", () => {
  expect(names({ regex: true, find: "IMG_(\\d+)", replace: "p$1" })).toEqual(["p001.JPG", "p002.JPG", "IMG.backup"]);
  expect(planNames(items, rule({ regex: true, find: "(" })).error).toContain("regex");
});

it("đổi chữ hoa thường", () => {
  expect(names({ letters: "lower" })[0]).toBe("img_001.JPG");
  expect(names({ letters: "upper", find: "img", replace: "a b" })[2]).toBe("A B.BACKUP");
  expect(names({ letters: "title", find: "IMG_", replace: "xin chào " })[0]).toBe("Xin Chào 001.JPG");
});

it("báo tên trống, ký tự cấm và tên trùng nhau", () => {
  expect(planNames(items, rule({ pattern: "x" })).error).toContain("trùng");
  expect(planNames(items, rule({ pattern: "{n}?" })).error).toContain("không dùng được");
  expect(planNames(items, rule({ pattern: "" })).error).toContain("trống");
});
