import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

function start(names = ["a.txt"]) {
  const ipc = fakeIpc(names);
  const opened: string[] = [];
  const openDir = ipc.openDir;
  ipc.openDir = (p, v, on) => (opened.push(p), openDir(p, v, on));
  ipc.places = async () => ({
    folders: [{ kind: "documents", name: "Tài liệu", path: "C:\\docs" }],
    pinned: [],
    drives: [{ path: "D:\\", free: null, total: null }],
    wsl: [{ name: "Ubuntu", path: "\\\\wsl.localhost\\Ubuntu" }],
  });
  const file = (name: string) => ({ name, path: `C:\\f\\${name}`, folder: "C:\\f" });
  ipc.home = vi.fn(async () => ({ favorites: [file("thich.txt")], recent: [file("moi.txt")] }));
  ipc.openPath = vi.fn(async () => {});
  ipc.favorite = vi.fn(async () => {});
  ipc.unfavorite = vi.fn(async () => {});
  ipc.subfolders = vi.fn(async (path: string) => (path === "D:\\" ? [{ name: "sau", path: "D:\\sau" }] : []));
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  return { ipc, opened, last: () => opened[opened.length - 1] };
}
const button = (name: string | RegExp) => screen.getByRole<HTMLButtonElement>("button", { name });
const goHome = async () => {
  fireEvent.click(await screen.findByRole("button", { name: "Home" }));
  await screen.findByText("moi.txt");
};
const menu = (name: string) => {
  fireEvent.contextMenu(button(new RegExp(`^${name}`)));
  return screen.getAllByRole("menuitem").map((m) => m.getAttribute("aria-label"));
};
const choose = (name: string) => fireEvent.click(screen.getByRole("menuitem", { name }));

it("Home hiện ba khối, không đọc thư mục nào, và Quay lại được", async () => {
  const { opened } = start();
  await goHome();
  expect(screen.getAllByRole("heading", { level: 3 }).map((h) => h.textContent)).toEqual(["Thường dùng", "Yêu thích", "Gần đây"]);
  expect(screen.getByRole("tab").textContent).toBe("Home");
  expect(screen.queryByRole("searchbox", { name: "Lọc theo tên" })).toBeNull();
  expect(opened).toEqual(["C:\\x"]);
  fireEvent.click(button("Quay lại"));
  await waitFor(() => expect(opened).toEqual(["C:\\x", "C:\\x"]));
});

it("bấm đúp hoặc Enter mở file; một lần bấm thì không", async () => {
  const { ipc } = start();
  await goHome();
  const item = button(/^moi\.txt/);
  fireEvent.click(item, { detail: 1 });
  expect(ipc.openPath).not.toHaveBeenCalled();
  fireEvent.doubleClick(item);
  fireEvent.click(item, { detail: 0 });
  expect(ipc.openPath).toHaveBeenCalledTimes(2);
  expect(ipc.openPath).toHaveBeenCalledWith("C:\\f\\moi.txt");
});

it("menu của file ở Home: Yêu thích và mở thư mục chứa", async () => {
  const { ipc, last } = start();
  await goHome();
  expect(menu("moi.txt")).toEqual(["Mở", "Mở thư mục chứa", "Thêm vào Yêu thích"]);
  choose("Thêm vào Yêu thích");
  await waitFor(() => expect(ipc.home).toHaveBeenCalledTimes(2));
  expect(ipc.favorite).toHaveBeenCalledWith("C:\\f\\moi.txt");
  menu("thich.txt");
  choose("Bỏ khỏi Yêu thích");
  expect(ipc.unfavorite).toHaveBeenCalledWith("C:\\f\\thich.txt");
  menu("moi.txt");
  choose("Mở thư mục chứa");
  expect(last()).toBe("C:\\f");
});

it("thêm file vào Yêu thích từ menu của Danh sách", async () => {
  const { ipc } = start();
  fireEvent.contextMenu(await screen.findByText("a.txt"));
  fireEvent.click(await screen.findByRole("menuitem", { name: "Thêm vào Yêu thích" }));
  await waitFor(() => expect(ipc.favorite).toHaveBeenCalledWith("C:\\x\\a.txt"));
});

it("ở Home không có lệnh file, lọc hay tìm", async () => {
  start();
  await goHome();
  expect(screen.queryByRole("button", { name: "Dán" })).toBeNull();
  fireEvent.keyDown(document.body, { key: "k", ctrlKey: true });
  fireEvent.keyDown(document.body, { key: "f", ctrlKey: true });
  expect(screen.getByText("moi.txt")).toBeTruthy();
  expect(screen.queryByRole("searchbox")).toBeNull();
});

it("cây thư mục: chỉ đọc khi mở ra, đi được tới thư mục con, thu gọn lại", async () => {
  const { ipc, last } = start();
  await screen.findByText("a.txt");
  const toggle = await screen.findByRole("button", { name: "Mở rộng D:" });
  expect(ipc.subfolders).not.toHaveBeenCalled();
  fireEvent.click(toggle);
  fireEvent.click(await screen.findByRole("button", { name: "sau" }));
  expect(last()).toBe("D:\\sau");
  fireEvent.click(button("Mở rộng sau"));
  await screen.findByText("Không có thư mục con");
  fireEvent.click(button("Thu gọn D:"));
  expect(screen.queryByRole("button", { name: "Mở rộng sau" })).toBeNull();
  expect(button("Ubuntu")).toBeTruthy();
});
