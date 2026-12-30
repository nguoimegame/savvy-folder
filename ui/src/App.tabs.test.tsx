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

const middle = (el: Element) => fireEvent(el, new MouseEvent("auxclick", { bubbles: true, button: 1 }));

function folders() {
  const ipc = fakeIpc(["Con", "a.txt"], { folders: ["Con"] });
  ipc.newWindow = vi.fn(async () => {});
  ipc.places = async () => ({
    folders: [{ kind: "downloads", name: "Tải xuống", path: "C:\\dl" }],
    pinned: [{ name: "Ghim sẵn", path: "D:\\ghim" }], wsl: [],
    drives: [],
  });
  ipc.pin = vi.fn(async () => {});
  ipc.unpin = vi.fn(async () => {});
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  return ipc;
}

it("bấm giữa vào thư mục, mục cột trái, cấp đường dẫn thì thêm tab mà không chuyển", async () => {
  folders();
  middle(await screen.findByText("Con"));
  await waitFor(() => expect(labels()).toEqual(["x", "Con"]));
  middle(await screen.findByRole("button", { name: "Tải xuống" }));
  middle(button("C:"));
  expect(labels()).toEqual(["x", "Con", "dl", "C:"]);
  middle(screen.getByText("a.txt"));
  await new Promise((r) => setTimeout(r));
  expect(tabs()).toHaveLength(4);
  expect(current()).toBe("x");
});

it("menu thư mục: tab mới, cửa sổ mới, ghim; Ctrl N mở cửa sổ ở thư mục đang xem", async () => {
  const ipc = folders();
  const menu = async (item: string) => {
    fireEvent.contextMenu(await screen.findByRole("row", { name: /^Con/ }));
    fireEvent.click(await screen.findByRole("menuitem", { name: new RegExp(item) }));
  };
  await menu("Mở trong tab mới");
  await waitFor(() => expect(labels()).toEqual(["x", "Con"]));
  await menu("Mở trong cửa sổ mới");
  await waitFor(() => expect(ipc.newWindow).toHaveBeenCalledWith("C:\\x\\Con"));
  await menu("Ghim vào cột trái");
  await waitFor(() => expect(ipc.pin).toHaveBeenCalledWith("C:\\x\\Con"));
  key("n");
  expect(ipc.newWindow).toHaveBeenLastCalledWith("C:\\x");
});

it("bấm phải mục ghim thì bỏ ghim được; thư mục có sẵn thì không", async () => {
  const ipc = folders();
  fireEvent.contextMenu(await screen.findByRole("button", { name: "Tải xuống" }));
  expect(screen.queryByRole("menuitem", { name: /Bỏ ghim/ })).toBeNull();
  fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
  fireEvent.contextMenu(screen.getByRole("button", { name: "Ghim sẵn" }));
  fireEvent.click(screen.getByRole("menuitem", { name: /Bỏ ghim/ }));
  expect(ipc.unpin).toHaveBeenCalledWith("D:\\ghim");
});

it("khôi phục tab đã lưu và lưu lại khi đổi; không keepTabs thì không ghi", async () => {
  localStorage.clear();
  const saved = { active: 1, tabs: [{ path: "C:\\a", key: "name" as const, desc: false, showHidden: false }, { path: "C:\\b", key: "size" as const, desc: true, showHidden: false }] };
  const view = render(<App ipc={fakeIpc(["a.txt"])} initialPath={"C:\\x"} saved={saved} keepTabs />);
  await screen.findByText("a.txt");
  expect(labels()).toEqual(["a", "b"]);
  expect(current()).toBe("b");
  expect(screen.getByRole("columnheader", { name: /^Dung lượng/ }).getAttribute("aria-sort")).toBe("descending");
  fireEvent.click(button("Lên thư mục cha"));
  await waitFor(() => expect(JSON.parse(localStorage.getItem("sfe.tabs")!).tabs[1].path).toBe("C:\\"));
  view.unmount();
  localStorage.clear();
  render(<App ipc={fakeIpc(["a.txt"])} initialPath={"C:\\x"} />);
  await screen.findByText("a.txt");
  expect(localStorage.getItem("sfe.tabs")).toBeNull();
});

it("rời tab khi nó chưa đọc xong thì lựa chọn cất từ trước vẫn còn", async () => {
  const { ipc } = start();
  fireEvent.click(await screen.findByText("b.txt"));
  key("t");
  await waitFor(() => expect(tabs()).toHaveLength(2));
  const openDir = ipc.openDir;
  ipc.openDir = async () => 99; // never signals read completion
  fireEvent.click(tabs()[0]);
  await waitFor(() => expect(tabs()[0].getAttribute("aria-selected")).toBe("true"));
  fireEvent.click(tabs()[1]);
  await waitFor(() => expect(tabs()[1].getAttribute("aria-selected")).toBe("true"));
  ipc.openDir = openDir;
  fireEvent.click(tabs()[0]);
  await waitFor(() => expect(chosen("b.txt")).toBe("true"));
});
