import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

function start(names = ["a.txt", "b.txt"], folders?: string[]) {
  const ipc = fakeIpc(names, { folders });
  ipc.openTerminal = vi.fn(async () => {});
  ipc.closeWindow = vi.fn(async () => {});
  render(<App ipc={ipc} initialPath="C:\x\y" />);
  return ipc;
}
const tabs = () => screen.getAllByRole("tab").map((t) => t.textContent);
const key = (k: string, more = {}) => fireEvent.keyDown(document.body, { key: k, ...more });
const palette = () => screen.queryByRole("dialog", { name: "Bảng lệnh" });
const peek = () => screen.queryByRole("region", { name: "Xem nhanh" });

it("Ctrl Shift T mở lại tab vừa đóng", async () => {
  start();
  await screen.findByText("a.txt");
  key("t", { ctrlKey: true });
  await waitFor(() => expect(tabs()).toHaveLength(2));
  fireEvent.click(screen.getByRole("button", { name: "Lên thư mục cha" }));
  key("w", { ctrlKey: true });
  await waitFor(() => expect(tabs()).toEqual(["y"]));
  key("T", { ctrlKey: true, shiftKey: true });
  await waitFor(() => expect(tabs()).toEqual(["y", "x"]));
  key("T", { ctrlKey: true, shiftKey: true });
  expect(tabs()).toEqual(["y", "x"]);
});

it("nút Terminal mở cửa sổ lệnh ở thư mục đang xem", async () => {
  const ipc = start();
  await screen.findByText("a.txt");
  fireEvent.click(screen.getByRole("button", { name: "Terminal" }));
  await waitFor(() => expect(ipc.openTerminal).toHaveBeenCalledTimes(1));
});

it("Ctrl Shift P mở bảng lệnh, lọc không cần dấu, Enter chạy lệnh", async () => {
  start();
  await screen.findByText("a.txt");
  key("P", { ctrlKey: true, shiftKey: true });
  const box = within(palette()!).getByRole("combobox");
  fireEvent.change(box, { target: { value: "tab moi" } });
  expect(within(palette()!).getAllByRole("option")[0].textContent).toContain("Tab mới");
  fireEvent.keyDown(box, { key: "Enter" });
  await waitFor(() => expect(tabs()).toHaveLength(2));
  expect(palette()).toBeNull();
});

it("Esc đóng bảng lệnh", async () => {
  start();
  await screen.findByText("a.txt");
  key("P", { ctrlKey: true, shiftKey: true });
  fireEvent.keyDown(within(palette()!).getByRole("combobox"), { key: "Escape" });
  expect(palette()).toBeNull();
});

it("Space xem nhanh mục đang chọn, Space lần nữa thì đóng", async () => {
  start();
  fireEvent.click(await screen.findByText("a.txt"));
  key(" ");
  await waitFor(() => expect(peek()).not.toBeNull());
  expect(within(peek()!).getByRole("heading").textContent).toBe("a.txt");
  key(" ");
  expect(peek()).toBeNull();
  key(" ");
  await waitFor(() => expect(peek()).not.toBeNull());
  key("Escape");
  expect(peek()).toBeNull();
});

it("bật Dung lượng thư mục trong Kiểu xem thì thư mục hiện tổng của nó", async () => {
  const ipc = fakeIpc(["Con", "a.txt"], { folders: ["Con"] });
  const listed = ipc.rows;
  ipc.rows = async (...args) => {
    const page = await listed(...args);
    return { ...page, rows: page.rows.map((r) => (r.kind === "folder" ? { ...r, size: null } : r)) };
  };
  ipc.folderSize = vi.fn(async () => 2048);
  render(<App ipc={ipc} initialPath="C:\x\y" />);
  await screen.findByText("Con");
  expect(ipc.folderSize).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Kiểu xem" }));
  fireEvent.click(screen.getByRole("menuitem", { name: /^Dung lượng thư mục/ }));
  await waitFor(() => expect(screen.getByRole("row", { name: /^Con/ }).textContent).toContain("2,0 KB"));
  expect(ipc.folderSize).toHaveBeenCalledTimes(1);
  localStorage.clear();
});

it("Đổi tên nhiều… xem trước rồi gửi tên mới theo thứ tự trên bảng", async () => {
  const ipc = start();
  ipc.renameItems = vi.fn(async () => [
    { id: 0, name: "a.txt", folder: false, modifiedMs: 0 },
    { id: 1, name: "b.txt", folder: false, modifiedMs: 0 },
  ]);
  ipc.fileRenameList = vi.fn(async () => ({ message: "xong", names: [], undoable: true }));
  await screen.findByText("a.txt");
  key("a", { ctrlKey: true });
  await waitFor(() => expect(screen.getByRole("button", { name: "Đổi tên nhiều…" })).toBeTruthy());
  fireEvent.click(screen.getByRole("button", { name: "Đổi tên nhiều…" }));
  const box = await screen.findByRole("dialog", { name: "Đổi tên nhiều mục" });
  fireEvent.change(within(box).getByLabelText("Mẫu tên"), { target: { value: "ảnh {n}" } });
  fireEvent.submit(box);
  await waitFor(() => expect(ipc.fileRenameList).toHaveBeenCalledWith(expect.any(Number), [0, 1], ["ảnh 1.txt", "ảnh 2.txt"]));
});
