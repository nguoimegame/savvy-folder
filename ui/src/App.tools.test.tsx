import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

beforeEach(() => localStorage.clear());

const MB = 1024 ** 2;

/** Runs a command from the command palette and returns the dialog it opens. */
async function open(ipc: ReturnType<typeof fakeIpc>, command: string, dialog: string) {
  render(<App ipc={ipc} initialPath="C:\x" />);
  await screen.findByText("a.jpg");
  fireEvent.keyDown(document.body, { key: "p", ctrlKey: true, shiftKey: true });
  const box = await screen.findByRole("combobox");
  fireEvent.change(box, { target: { value: command } });
  fireEvent.keyDown(box, { key: "Enter" });
  return screen.findByRole("dialog", { name: dialog });
}

it("ảnh mờ và ảnh thiếu sáng tách nhóm, không chọn sẵn, xóa được cả nhóm", async () => {
  const ipc = fakeIpc(["a.jpg"]);
  ipc.findPoorPhotos = vi.fn(async () => ({
    photos: [{ path: "mo.jpg", size: MB, dark: false }, { path: "toi.jpg", size: 2 * MB, dark: true }, { path: "toi2.jpg", size: 3 * MB, dark: true }],
    complete: true,
  }));
  ipc.deletePoorPhotos = vi.fn(async () => ({ message: "Đã xóa 2 mục", names: [], undoable: true }));
  const dialog = await open(ipc, "anh mo thieu sang", "Ảnh mờ, thiếu sáng");
  const dark = await within(dialog).findByRole("group", { name: /^Ảnh thiếu sáng/ });
  expect(within(dark).getAllByRole("checkbox")).toHaveLength(2);
  expect(within(dialog).getByRole<HTMLButtonElement>("button", { name: "Vào Thùng rác" }).disabled).toBe(true);
  fireEvent.click(within(dark).getByRole("button", { name: "Chọn tất cả" }));
  fireEvent.click(within(dialog).getByRole("button", { name: "Vào Thùng rác 2 file (5,0 MB)" }));
  expect(ipc.findPoorPhotos).toHaveBeenCalledWith("C:\\x");
  await waitFor(() => expect(ipc.deletePoorPhotos).toHaveBeenCalledWith([1, 2]));
});

it("gỡ ứng dụng: lọc theo tên, mở đúng trình gỡ, đọc lại khi quay về cửa sổ", async () => {
  const ipc = fakeIpc(["a.jpg"]);
  const steam = { id: "machine\\Steam", name: "Steam", publisher: "Valve", version: "2", size: 9 * MB };
  const other = { id: "user\\Khac", name: "Khác", publisher: "", version: "", size: null };
  ipc.installedApps = vi.fn(async () => [steam, other]);
  ipc.uninstallApp = vi.fn(async () => {});
  const dialog = await open(ipc, "go ung dung", "Gỡ ứng dụng");
  expect(await within(dialog).findAllByRole("row")).toHaveLength(2);
  fireEvent.change(within(dialog).getByRole("searchbox"), { target: { value: "valve" } });
  expect(within(dialog).getAllByRole("row")).toHaveLength(1);
  fireEvent.click(within(dialog).getByRole("button", { name: "Gỡ Steam" }));
  expect(ipc.uninstallApp).toHaveBeenCalledWith("machine\\Steam");
  ipc.installedApps = vi.fn(async () => [other]);
  fireEvent.focus(window);
  expect(await within(dialog).findByText("Không thấy ứng dụng nào.")).toBeTruthy();
});

it("tối ưu hiệu năng: đổi ngay khi bấm, lỗi thì trả lại như cũ, mục của mọi người dùng bị khóa", async () => {
  const ipc = fakeIpc(["a.jpg"]);
  ipc.performanceLook = vi.fn(async () => ({
    apps: [
      { exe: "C:\\chat.exe", name: "Chat", bytes: 300 * MB, cpu: 4.4, sleeping: false },
      { exe: "C:\\nghi.exe", name: "Nghỉ", bytes: 0, cpu: 0, sleeping: true },
    ],
    startup: [
      { id: "user\\Chat", name: "Chat nền", command: "C:\\chat.exe", enabled: true, locked: false },
      { id: "machine\\Driver", name: "Driver", command: "C:\\d.exe", enabled: true, locked: true },
    ],
  }));
  ipc.setAppSleeping = vi.fn(async () => {});
  ipc.setStartupApp = vi.fn(async () => Promise.reject({ code: "io", message: "Mục khởi động này không còn nữa." }));
  const dialog = await open(ipc, "toi uu hieu nang", "Tối ưu hiệu năng");
  const box = (name: string) => within(dialog).getByRole<HTMLInputElement>("checkbox", { name });
  await within(dialog).findByText("CPU 4%");
  expect([box("Chat").checked, box("Nghỉ").checked, box("Driver").disabled]).toEqual([false, true, true]);
  fireEvent.click(box("Chat"));
  expect(ipc.setAppSleeping).toHaveBeenCalledWith("C:\\chat.exe", true);
  expect(box("Chat").checked).toBe(true);
  fireEvent.click(box("Nghỉ"));
  expect(ipc.setAppSleeping).toHaveBeenLastCalledWith("C:\\nghi.exe", false);
  await act(async () => void fireEvent.click(box("Chat nền")));
  expect(ipc.setStartupApp).toHaveBeenCalledWith("user\\Chat", false);
  expect((await within(dialog).findByRole("alert")).textContent).toBe("Mục khởi động này không còn nữa.");
  expect(box("Chat nền").checked).toBe(true);
});
