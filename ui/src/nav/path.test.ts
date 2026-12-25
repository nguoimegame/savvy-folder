import { expect, it } from "vitest";
import { crumbs, parentOf, samePath } from "./path";

it("thư mục cha trên ổ đĩa và máy chủ", () => {
  expect(parentOf("C:\\Users\\Minh")).toBe("C:\\Users");
  expect(parentOf("C:\\Users")).toBe("C:\\");
  expect(parentOf("D:/a/b/")).toBe("D:\\a");
  expect(parentOf("\\\\may\\chia\\a")).toBe("\\\\may\\chia");
  for (const root of ["C:\\", "C:", "\\\\may\\chia", ""]) expect(parentOf(root)).toBeUndefined();
});

it("giữ tiền tố \\\\?\\ khi thư mục cha còn tên Windows dễ nhầm, bỏ khi không cần", () => {
  expect(parentOf("\\\\?\\C:\\a\\kho.\\x")).toBe("\\\\?\\C:\\a\\kho.");
  expect(parentOf("\\\\?\\C:\\a\\kho.")).toBe("C:\\a");
  expect(parentOf("\\\\?\\UNC\\may\\chia\\nul\\x")).toBe("\\\\?\\UNC\\may\\chia\\nul");
  expect(parentOf("\\\\?\\UNC\\may\\chia\\x.")).toBe("\\\\may\\chia");
});

it("từng cấp của đường dẫn", () => {
  expect(crumbs("C:\\Users\\Minh").map((c) => c.label)).toEqual(["C:", "Users", "Minh"]);
  expect(crumbs("\\\\may\\chia\\a").map((c) => c.label)).toEqual(["\\\\may\\chia", "a"]);
  expect(crumbs("lạ lắm")).toEqual([{ label: "lạ lắm", path: "lạ lắm" }]);
});

it("cùng một thư mục dù khác hoa thường, dấu gạch hay dấu cuối", () => {
  expect(samePath("D:\\", "d:/")).toBe(true);
  expect(samePath("C:/Users/Minh/", "c:\\users\\minh")).toBe(true);
  expect(samePath("C:\\kho.", "C:\\kho")).toBe(false);
});
