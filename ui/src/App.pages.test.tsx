import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

const rowOf = (name: string) => screen.getByRole("row", { name: new RegExp(name) });
const key = (k: string, more: KeyboardEventInit = {}, on: Element = document.activeElement ?? document.body) => fireEvent.keyDown(on, { key: k, ...more });
const labels = () => screen.getAllByRole("menuitem").map((i) => i.getAttribute("aria-label"));
const item = (name: string) => screen.getByRole("menuitem", { name });
const picked = () => screen.queryAllByRole("row", { selected: true }).length;

async function start(names = ["a.txt", "b.txt", "kho"]) {
  const ipc = fakeIpc(names, { folders: ["kho"] });
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  await screen.findByText(names[0]);
  return ipc;
}

it("Enter mở mọi mục đang chọn; thư mục mở ở tab mới", async () => {
  const ipc = await start();
  const open = vi.spyOn(ipc, "openItem");
  for (const name of ["a.txt", "b.txt", "kho"]) fireEvent.click(rowOf(name), { ctrlKey: true });
  key("Enter", {}, document.body);
  expect(open.mock.calls.map((c) => c[1]).sort()).toEqual([0, 1]);
  await waitFor(() => expect(screen.getAllByRole("tab")).toHaveLength(2));
});

it("Thùng rác: chọn bằng phím, khôi phục từ menu", async () => {
  const ipc = await start();
  const trashed = (name: string) => ({ id: name, name, from: "C:\\x", deletedMs: 0, size: 1, folder: false });
  ipc.binList = async () => [trashed("một"), trashed("hai"), trashed("ba")];
  const restore = vi.spyOn(ipc, "binRestore");
  fireEvent.click(screen.getByRole("button", { name: "Thùng rác" }));
  await screen.findByText("một");
  const table = screen.getByRole("table");
  table.focus();
  key("ArrowDown");
  expect(picked()).toBe(1);
  key("ArrowDown", { shiftKey: true });
  expect(picked()).toBe(2);
  key("F10", { shiftKey: true });
  expect(labels()).toEqual(["Khôi phục", "Chọn tất cả"]);
  fireEvent.click(item("Khôi phục"));
  expect(restore).toHaveBeenCalledExactlyOnceWith(["một", "hai"]);
});

it("Máy này: mở bằng Enter, menu chép về Tải xuống", async () => {
  const ipc = await start();
  ipc.shellList = async () => [{ name: "Điện thoại", parsing: "::{phone}", folder: false }] as never;
  const open = vi.spyOn(ipc, "shellOpen");
  const copy = vi.spyOn(ipc, "shellCopyToDownloads");
  fireEvent.click(screen.getByRole("button", { name: "Máy này" }));
  await screen.findByText("Điện thoại");
  screen.getByRole("table").focus();
  key("End");
  key("Enter");
  expect(open).toHaveBeenCalledExactlyOnceWith("::{phone}");
  fireEvent.contextMenu(rowOf("Điện thoại"));
  expect(labels()).toEqual(["Mở", "Chép vào Tải xuống"]);
  fireEvent.click(item("Chép vào Tải xuống"));
  expect(copy).toHaveBeenCalledExactlyOnceWith(["::{phone}"]);
});

it("kết quả của Windows: menu và Enter mở file hoặc thư mục chứa", async () => {
  const ipc = await start();
  ipc.findWindows = async () => ({ files: [{ name: "trong.txt", folder: "C:\\y", size: 1, modifiedMs: 0, isFolder: false }], complete: true });
  const open = vi.spyOn(ipc, "openPath");
  key("k", { ctrlKey: true }, document.body);
  fireEvent.change(screen.getByRole("searchbox", { name: /^Tìm trong/ }), { target: { value: "trong" } });
  fireEvent.click(await screen.findByRole("button", { name: "Tìm trên cả máy" }));
  await screen.findByText("trong.txt");
  screen.getByRole("table").focus();
  key("ArrowDown");
  key("Enter");
  expect(open).toHaveBeenCalledExactlyOnceWith("C:\\y\\trong.txt");
  fireEvent.contextMenu(rowOf("trong.txt"));
  expect(labels()).toEqual(["Mở", "Mở thư mục chứa", "Chép đường dẫn"]);
});
