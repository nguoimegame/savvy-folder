import { expect, it } from "vitest";
import { byType, filterOf } from "./TypesDialog";

it("gộp đuôi file thành loại, lớn nhất trước", () => {
  const found = byType([
    { ext: "vhdx", size: 90, files: 1 },
    { ext: "mp4", size: 60, files: 2 },
    { ext: "mkv", size: 50, files: 1 },
    { ext: "", size: 5, files: 3 },
    { ext: "jpg", size: 0, files: 4 },
  ]);
  expect(found).toEqual([
    { type: "video", size: 110, files: 3, exts: ["mp4", "mkv"] },
    { type: "file", size: 95, files: 4, exts: ["vhdx"] },
    { type: "image", size: 0, files: 4, exts: [] },
  ]);
});

it("bộ lọc giữ đúng loại; loại khác là phần còn lại", () => {
  expect(filterOf("sheet")).toBe("*.xls;*.xlsx;*.ods;*.csv");
  const rest = filterOf("file").split(";");
  expect(rest).toContain("|*.mp4");
  expect(rest.every((part) => part.startsWith("|*."))).toBe(true);
});
