import { fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { App } from "../App";
import { fakeIpc } from "../listing/fakeIpc";
import { loadPrefs } from "../settings/prefs";
import { visibleEntries } from "./commands";
import type { Entry } from "./Menu";

beforeEach(() => localStorage.clear());

const labels = () => screen.getAllByRole("menuitem").map((i) => i.getAttribute("aria-label"));
const hide = (...menuHidden: string[]) => localStorage.setItem("sfe.prefs", JSON.stringify({ menuHidden }));
async function start() {
  const ipc = fakeIpc(["kho", "f1"], { folders: ["kho"] });
  const load = vi.spyOn(ipc, "menuLoad");
  render(<App ipc={ipc} initialPath="C:\x" />);
  await screen.findByText("f1");
  return { ipc, load };
}
const rightClick = (name: string) => fireEvent.contextMenu(screen.getByRole("row", { name: new RegExp(`^${name}`) }));

it("ẩn lệnh thì bỏ luôn vạch ngăn ở đầu, ở cuối và đứng liền nhau", () => {
  const entries: Entry[] = [{ id: "open", label: "Mở" }, "-", { id: "cut", label: "Cắt" }, "-", { id: "delete", label: "Xóa" }, "-", { label: "Khác" }];
  const shown = (...hidden: Parameters<typeof visibleEntries>[1]) => visibleEntries(entries, hidden).map((e) => (e === "-" ? e : e.label));
  expect(shown()).toEqual(["Mở", "-", "Cắt", "-", "Xóa", "-", "Khác"]);
  expect(shown("open")).toEqual(["Cắt", "-", "Xóa", "-", "Khác"]);
  expect(shown("cut")).toEqual(["Mở", "-", "Xóa", "-", "Khác"]);
  expect(shown("open", "cut", "delete")).toEqual(["Khác"]);
  expect(visibleEntries([{ label: "A" }, "-", { id: "cut", label: "Cắt" }], ["cut"])).toEqual([{ label: "A" }]);
});

it("dữ liệu lưu bị hỏng hoặc có lệnh lạ thì bỏ qua", () => {
  hide("cut", "cut", "lệnh lạ");
  expect(loadPrefs().menuHidden).toEqual(["cut"]);
  localStorage.setItem("sfe.prefs", JSON.stringify({ menuHidden: "cut" }));
  expect(loadPrefs().menuHidden).toEqual([]);
});

it("tắt lệnh trong Cài đặt thì menu của file bỏ lệnh đó, và nhớ qua lần mở sau", async () => {
  await start();
  fireEvent.click(screen.getByRole("button", { name: "Cài đặt" }));
  fireEvent.click(screen.getByRole("tab", { name: "Menu chuột phải" }));
  const items = within(screen.getByRole("group", { name: "File và thư mục" }));
  fireEvent.click(items.getByRole("checkbox", { name: "Nén thành ZIP" }));
  fireEvent.click(items.getByRole("checkbox", { name: "Thêm vào Yêu thích" }));
  fireEvent.click(screen.getByRole("button", { name: "Đóng" }));
  rightClick("f1");
  expect(labels()).toEqual(["Mở", "Cắt", "Sao chép", "Chuyển đến", "Chọn để so sánh", "Đổi tên", "Xóa", "Thuộc tính", "Ứng dụng khác", "Menu Windows đầy đủ…"]);
  expect(loadPrefs().menuHidden).toEqual(["compress", "favorite"]);
});

it("Hiện lại tất cả trả menu về như cũ", async () => {
  hide("cut", "paste");
  await start();
  fireEvent.click(screen.getByRole("button", { name: "Cài đặt" }));
  fireEvent.click(screen.getByRole("tab", { name: "Menu chuột phải" }));
  const reset = screen.getByRole<HTMLButtonElement>("button", { name: "Hiện lại tất cả" });
  expect(screen.getByRole<HTMLInputElement>("checkbox", { name: "Cắt" }).checked).toBe(false);
  fireEvent.click(reset);
  expect(screen.getByRole<HTMLInputElement>("checkbox", { name: "Cắt" }).checked).toBe(true);
  expect(reset.disabled).toBe(true);
  expect(loadPrefs().menuHidden).toEqual([]);
});

it("ẩn Ứng dụng khác thì không hỏi lệnh của app khác", async () => {
  hide("others");
  const { load } = await start();
  rightClick("f1");
  expect(labels()).not.toContain("Ứng dụng khác");
  expect(load).not.toHaveBeenCalled();
});

it("ẩn hết thì vẫn còn Menu Windows đầy đủ, ở cả vùng trống", async () => {
  hide("open", "newTab", "newWindow", "pin", "favorite", "cut", "copy", "pasteInto", "moveTo", "compare", "rename", "suggestName", "compress", "extract", "delete", "properties", "others", "paste", "newFolder", "newText", "newTypes", "shortcut");
  await start();
  rightClick("f1");
  expect(labels()).toEqual(["Menu Windows đầy đủ…"]);
  fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
  fireEvent.contextMenu(screen.getByRole("grid").querySelector(".scroller")!);
  expect(screen.getByRole("menu", { name: "Lệnh cho thư mục này" })).toBeTruthy();
  expect(labels()).toEqual(["Menu Windows đầy đủ…"]);
});
