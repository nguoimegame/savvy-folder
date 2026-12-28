import { beforeEach, expect, it } from "vitest";
import { load, save } from "./saved";

beforeEach(() => localStorage.clear());
const tab = { path: "C:\\a", key: "size" as const, desc: true, showHidden: true };

it("ghi rồi đọc lại", () => {
  save({ active: 0, tabs: [tab] });
  expect(load()).toEqual({ active: 0, tabs: [tab] });
});

it("hỏng, rỗng hoặc sai kiểu thì coi như chưa lưu; active ngoài khoảng thì về 0", () => {
  expect(load()).toBeUndefined();
  for (const bad of ["{", "null", "[]", '{"tabs":[]}', '{"active":0,"tabs":[{"path":1}]}']) {
    localStorage.setItem("sfe.tabs", bad);
    expect(load(), bad).toBeUndefined();
  }
  localStorage.setItem("sfe.tabs", JSON.stringify({ active: 9, tabs: [{ path: "C:\\a" }] }));
  expect(load()).toEqual({ active: 0, tabs: [{ path: "C:\\a", key: "name", desc: false, showHidden: false }] });
});

it("tab lưu ở trang đã bỏ thì về Home", () => {
  save({ active: 0, tabs: [{ ...tab, path: "sfe:pc" }, { ...tab, path: "sfe:libraries" }] });
  expect(load()?.tabs.map((t) => t.path)).toEqual(["sfe:home", "sfe:home"]);
});
