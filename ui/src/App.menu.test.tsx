import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import type { MenuItem } from "./ipc";
import { fakeIpc } from "./listing/fakeIpc";

const rowOf = (name: string) => screen.getByRole("row", { name: new RegExp(`^${name}`) });
const labels = () => screen.getAllByRole("menuitem").map((i) => i.getAttribute("aria-label"));
const choose = (name: string) => fireEvent.click(screen.getByRole("menuitem", { name }));
const SHELL = ["Thuộc tính", "Ứng dụng khác", "Menu Windows đầy đủ…"];

async function open(names = ["kho", "f1", "f2"]) {
  const ipc = fakeIpc(names, { folders: ["kho"] });
  render(<App ipc={ipc} initialPath="C:\x" />);
  await screen.findByText(names[0]);
  return ipc;
}

it("menu có lệnh hợp với thứ đang chọn, và không chờ Windows", async () => {
  const ipc = await open();
  ipc.menuLoad = () => new Promise(() => {});
  fireEvent.contextMenu(rowOf("f1"));
  expect(labels()).toEqual(["Mở", "Thêm vào Yêu thích", "Cắt", "Sao chép", "Chuyển đến", "Chọn để so sánh", "Đổi tên", "Nén thành ZIP", "Xóa", ...SHELL]);
  fireEvent.contextMenu(rowOf("kho"));
  expect(labels()).toEqual(["Mở", "Mở trong tab mới", "Mở trong cửa sổ mới", "Ghim vào cột trái", "Cắt", "Sao chép", "Dán vào thư mục này", "Chuyển đến", "Chọn để so sánh", "Đổi tên", "Nén thành ZIP", "Xóa", ...SHELL]);
  fireEvent.click(rowOf("f1"), { ctrlKey: true });
  fireEvent.contextMenu(rowOf("f1"));
  expect(labels()).toEqual(["Cắt", "Sao chép", "Chuyển đến", "So sánh hai mục đang chọn", "Nén thành ZIP", "Xóa", ...SHELL]);
});

it("lệnh trong menu chạy đúng mục", async () => {
  const ipc = await open();
  const spies = {
    open: vi.spyOn(ipc, "openItem"),
    copy: vi.spyOn(ipc, "fileClipboard"),
    into: vi.spyOn(ipc, "filePasteInto"),
    properties: vi.spyOn(ipc, "fileProperties"),
  };
  fireEvent.contextMenu(rowOf("f1"));
  choose("Mở");
  expect(spies.open).toHaveBeenCalledExactlyOnceWith(1, 1);
  expect(screen.queryByRole("menu")).toBeNull();
  fireEvent.contextMenu(rowOf("f2"));
  choose("Cắt");
  expect(spies.copy).toHaveBeenCalledExactlyOnceWith(1, [2], true);
  fireEvent.contextMenu(rowOf("f2"));
  choose("Thuộc tính");
  expect(spies.properties).toHaveBeenCalledExactlyOnceWith(1, [2]);
  fireEvent.contextMenu(rowOf("f2"));
  choose("Đổi tên");
  expect(document.activeElement).toBe(screen.getByRole("textbox", { name: "Tên mới" }));
  fireEvent.contextMenu(rowOf("kho"));
  choose("Dán vào thư mục này");
  expect(spies.into).toHaveBeenCalledExactlyOnceWith(1, 0);
});

it("lệnh của app khác chạy xong thì đọc lại thư mục", async () => {
  const ipc = await open();
  const zip: MenuItem = { id: 9, title: "Nén", separator: false, disabled: false, checked: false, icon: null, children: [] };
  ipc.menuLoad = async () => ({ token: 5, items: [zip] });
  const run = vi.spyOn(ipc, "menuRun");
  fireEvent.contextMenu(rowOf("f1"));
  choose("Ứng dụng khác");
  fireEvent.click(await screen.findByRole("menuitem", { name: "Nén" }));
  expect(run).toHaveBeenCalledExactlyOnceWith(1, [1], 5, 9);
  await waitFor(() => expect(ipc.opened).toBe(2));
});

it("danh sách được đọc lại thì menu đóng, vì id đã đổi nghĩa", async () => {
  const ipc = await open();
  let finish!: () => void;
  ipc.filePaste = () => new Promise((resolve) => (finish = () => resolve({ message: "Đã chép 1 mục", names: ["f9"], undoable: true })));
  fireEvent.keyDown(document.body, { key: "v", ctrlKey: true });
  fireEvent.contextMenu(rowOf("f1"));
  screen.getByRole("menu");
  await act(async () => finish());
  await waitFor(() => expect(ipc.opened).toBe(2));
  await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
});

it("trong kết quả tìm kiếm, Esc chỉ đóng menu; phím tắt của app không chạy khi menu mở", async () => {
  await open(["f0", "f1"]);
  fireEvent.keyDown(document.body, { key: "k", ctrlKey: true });
  fireEvent.change(await screen.findByRole("searchbox", { name: /^Tìm trong/ }), { target: { value: "f" } });
  await screen.findByRole("grid", { name: "Kết quả tìm kiếm" });
  fireEvent.contextMenu(await screen.findByRole("row", { name: /^f0/ }));
  fireEvent.keyDown(screen.getByRole("menu"), { key: "Backspace" });
  fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
  expect(screen.queryByRole("menu")).toBeNull();
  screen.getByRole("grid", { name: "Kết quả tìm kiếm" });
});
