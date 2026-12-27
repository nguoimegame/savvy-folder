import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

function start(path = "C:\\x\\y", names = ["a.txt", "b.txt"]) {
  const ipc = fakeIpc(names);
  const opened: string[] = [];
  const openDir = ipc.openDir;
  ipc.openDir = (p, v, on) => (opened.push(p), openDir(p, v, on));
  ipc.findIds = async (_session, wanted) => wanted.map((n) => names.indexOf(n)).filter((i) => i >= 0);
  ipc.closeWindow = vi.fn(async () => {});
  render(<App ipc={ipc} initialPath={path} />);
  return { ipc, opened, last: () => opened[opened.length - 1] };
}
const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });
const tabs = () => screen.getAllByRole("tab");
const labels = () => tabs().map((t) => t.textContent);
const current = () => tabs().find((t) => t.getAttribute("aria-selected") === "true")!.textContent;
const key = (k: string, more = {}) => fireEvent.keyDown(document.body, { key: k, ctrlKey: true, ...more });
const chosen = (name: string) => screen.getByRole("row", { name: new RegExp(`^${name}`) }).getAttribute("aria-selected");

it("Ctrl T mở tab ở thư mục đang xem và chuyển sang, Ctrl W đóng", async () => {
  const { last } = start();
  await screen.findByText("a.txt");
  expect(labels()).toEqual(["y"]);
  key("t");
  await waitFor(() => expect(labels()).toEqual(["y", "y"]));
  fireEvent.click(button("Lên thư mục cha"));
  expect(labels()).toEqual(["y", "x"]);
  key("w");
  await waitFor(() => expect(labels()).toEqual(["y"]));
  await waitFor(() => expect(last()).toBe("C:\\x\\y"));
});

it("mỗi tab giữ đường dẫn, lịch sử, sắp xếp, bộ lọc và mục đang chọn", async () => {
  const { last } = start();
  fireEvent.click(await screen.findByText("b.txt"));
  key("t");
  await waitFor(() => expect(tabs()).toHaveLength(2));
  fireEvent.click(button("Lên thư mục cha"));
  fireEvent.click(await screen.findByRole("button", { name: /^Dung lượng/ }));
  key("Tab");
  await waitFor(() => expect(current()).toBe("y"));
  await waitFor(() => expect(chosen("b.txt")).toBe("true"));
  expect(last()).toBe("C:\\x\\y");
  expect(button("Quay lại").disabled).toBe(true);
  expect(screen.getByRole("columnheader", { name: /^Tên/ }).getAttribute("aria-sort")).toBe("ascending");
  key("Tab", { shiftKey: true });
  await waitFor(() => expect(current()).toBe("x"));
  expect(button("Quay lại").disabled).toBe(false);
  expect(screen.getByRole("columnheader", { name: /^Dung lượng/ }).getAttribute("aria-sort")).toBe("descending");
});

it("hai tab cùng đường dẫn vẫn đọc lại và trả đúng lựa chọn", async () => {
  const { opened } = start();
  fireEvent.click(await screen.findByText("a.txt"));
  key("t");
  await waitFor(() => expect(tabs()).toHaveLength(2));
  fireEvent.click(await screen.findByText("b.txt"));
  const before = opened.length;
  fireEvent.click(tabs()[0]);
  await waitFor(() => expect(chosen("a.txt")).toBe("true"));
  expect(chosen("b.txt")).toBe("false");
  expect(opened.length).toBe(before + 1);
});

it("đóng tab cuối thì đóng cửa sổ; đang mở Cài đặt thì Ctrl W không làm gì", async () => {
  const { ipc } = start();
  await screen.findByText("a.txt");
  fireEvent.click(button("Cài đặt"));
  key("w");
  expect(ipc.closeWindow).not.toHaveBeenCalled();
  fireEvent.keyDown(document.body, { key: "Escape" });
  key("w");
  expect(ipc.closeWindow).toHaveBeenCalled();
});

it("bấm giữa vào tab thì đóng tab đó, không chuyển", async () => {
  start();
  await screen.findByText("a.txt");
  fireEvent.click(button("Tab mới"));
  await waitFor(() => expect(tabs()).toHaveLength(2));
  fireEvent(tabs()[0], new MouseEvent("auxclick", { bubbles: true, button: 1 }));
  await waitFor(() => expect(tabs()).toHaveLength(1));
  expect(current()).toBe("y");
});
