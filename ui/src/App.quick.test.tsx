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
