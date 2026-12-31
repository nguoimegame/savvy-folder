import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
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
    drives: [{ path: "D:\\", free: 2 ** 30, total: 4 * 2 ** 30 }],
    wsl: [{ name: "Ubuntu", path: "\\\\wsl.localhost\\Ubuntu" }],
  });
  const file = (name: string, openedMs: number | null = null) => ({ name, path: `C:\\f\\${name}`, folder: "C:\\f", openedMs });
  ipc.home = vi.fn(async () => ({ favorites: [file("thich.txt")], recent: [file("moi.txt", Date.now()), file("Ảnh Đà Lạt.jpg", 0)] }));
  ipc.forgetRecent = vi.fn(async () => {});
  ipc.openPath = vi.fn(async () => {});
  ipc.favorite = vi.fn(async () => {});
  ipc.unfavorite = vi.fn(async () => {});
  ipc.subfolders = vi.fn(async (path: string) => (path === "D:\\" ? [{ name: "sau", path: "D:\\sau" }] : []));
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  return { ipc, opened, last: () => opened[opened.length - 1] };
}
beforeEach(() => localStorage.clear());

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

it("Home hiện các khối, không đọc thư mục nào, và Quay lại được", async () => {
  const { opened } = start();
  await goHome();
  expect(screen.getAllByRole("heading", { level: 3 }).map((h) => h.textContent)).toEqual(["Thường dùng", "Ổ đĩa", "Thư mục gần đây", "Yêu thích", "Gần đây"]);
  expect(screen.getByRole("tab").textContent).toBe("Home");
  expect(screen.getAllByRole("searchbox")).toHaveLength(1);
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
  expect(menu("moi.txt")).toEqual(["Mở", "Mở thư mục chứa", "Chép đường dẫn", "Thêm vào Yêu thích", "Bỏ khỏi Gần đây"]);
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

it("ở Home không có lệnh file hay tìm; Ctrl F vào ô lọc của trang", async () => {
  start();
  await goHome();
  expect(screen.queryByRole("button", { name: "Dán" })).toBeNull();
  fireEvent.keyDown(document.body, { key: "k", ctrlKey: true });
  expect(screen.getByText("moi.txt")).toBeTruthy();
  const box = screen.getByRole("searchbox");
  expect(document.activeElement).not.toBe(box);
  fireEvent.keyDown(document.body, { key: "f", ctrlKey: true });
  await waitFor(() => expect(document.activeElement).toBe(box));
});

it("lọc cả trang, không cần dấu; mũi tên xuống tới file", async () => {
  start();
  await goHome();
  const box = screen.getByRole("searchbox");
  fireEvent.change(box, { target: { value: "da lat" } });
  expect(screen.getAllByRole("heading", { level: 3 }).map((h) => h.textContent)).toEqual(["Gần đây"]);
  fireEvent.keyDown(box, { key: "ArrowDown" });
  expect(document.activeElement).toBe(button(/^Ảnh Đà Lạt/));
  fireEvent.change(box, { target: { value: "khongco" } });
  expect(screen.getByText("Không có mục nào khớp “khongco”")).toBeTruthy();
  fireEvent.keyDown(box, { key: "Escape" });
  expect(screen.getByText("moi.txt")).toBeTruthy();
});

it("file gần đây nhóm theo ngày, lọc theo loại, bỏ khỏi danh sách", async () => {
  const { ipc } = start();
  await goHome();
  expect(screen.getAllByRole("heading", { level: 4 }).map((h) => h.textContent)).toEqual(["Hôm nay", "Cũ hơn"]);
  const types = within(screen.getByRole("group", { name: "Loại" }));
  expect(types.getAllByRole("button").map((b) => b.textContent)).toEqual(["Tất cả", "Tài liệu", "Ảnh"]);
  fireEvent.click(types.getByRole("button", { name: "Ảnh" }));
  expect(screen.queryByText("moi.txt")).toBeNull();
  menu("Ảnh Đà Lạt");
  choose("Bỏ khỏi Gần đây");
  await waitFor(() => expect(ipc.home).toHaveBeenCalledTimes(2));
  expect(ipc.forgetRecent).toHaveBeenCalledWith("C:\\f\\Ảnh Đà Lạt.jpg");
});

it("thư mục gần đây: mở lại, ghim, bỏ hết", async () => {
  const { ipc, last } = start();
  ipc.pin = vi.fn(async () => {});
  await screen.findByText("a.txt");
  await goHome();
  const tile = () => screen.getByTitle("C:\\x");
  fireEvent.contextMenu(tile());
  choose("Ghim vào cột trái");
  await waitFor(() => expect(ipc.pin).toHaveBeenCalledWith("C:\\x"));
  fireEvent.click(tile());
  expect(last()).toBe("C:\\x");
  await screen.findByText("a.txt");
  await goHome();
  fireEvent.click(button("Bỏ hết"));
  await waitFor(() => expect(screen.queryByTitle("C:\\x")).toBeNull());
  expect(screen.queryByRole("heading", { name: "Thư mục gần đây" })).toBeNull();
});

it("ổ đĩa ở Home: dung lượng trống và lệnh dọn", async () => {
  start();
  await goHome();
  const drive = screen.getByTitle("D:\\");
  expect(drive.textContent).toContain("1.0 GB trống".replace(".", ","));
  fireEvent.contextMenu(drive);
  expect(screen.getAllByRole("menuitem").map((m) => m.getAttribute("aria-label"))).toContain("Bản đồ dung lượng");
  choose("Giải phóng dung lượng…");
  expect(await screen.findByRole("dialog")).toBeTruthy();
});

it("khối đã thu gọn vẫn thu gọn khi quay lại", async () => {
  start();
  await goHome();
  fireEvent.click(button("Yêu thích"));
  expect(screen.queryByText("thich.txt")).toBeNull();
  fireEvent.click(button("Quay lại"));
  await screen.findByText("a.txt");
  await goHome();
  expect(button("Yêu thích").getAttribute("aria-expanded")).toBe("false");
  expect(screen.queryByText("thich.txt")).toBeNull();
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
