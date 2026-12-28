import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { App } from "./App";
import type { View } from "./ipc";
import { fakeIpc } from "./listing/fakeIpc";
import { clearThumbs } from "./listing/thumbs";

afterEach(() => (localStorage.clear(), clearThumbs()));

function start(names = ["a.txt", "b.txt", "c.md"], folders: string[] = []) {
  const ipc = fakeIpc(names, { folders });
  const views: View[] = [];
  const setView = ipc.setView;
  ipc.setView = (s, v) => (views.push(v), setView(s, v));
  const rows = ipc.rows;
  ipc.rows = async (s, start, len) => ({
    ...(await rows(s, start, len)),
    groups: views.at(-1)?.group ? [{ label: "md", count: 1 }, { label: "txt", count: 2 }] : [],
  });
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  return { ipc, views };
}
const choose = (name: string) => {
  fireEvent.click(screen.getByRole("button", { name: "Kiểu xem" }));
  fireEvent.click(screen.getByRole("menuitem", { name }));
};
const headers = () => screen.getAllByRole("columnheader").map((h) => h.textContent?.replace(/[↑↓]/g, "").trim());
const column = (name: string) => screen.getByRole("columnheader", { name: new RegExp(`^${name}`) });
const toggle = (name: string) => {
  fireEvent.contextMenu(column("Tên"));
  fireEvent.click(screen.getByRole("menuitem", { name }));
};

it("nhóm theo loại thì có tiêu đề nhóm kèm số mục", async () => {
  const { views } = start();
  await screen.findByText("a.txt");
  choose("Nhóm theo Loại");
  await waitFor(() => expect(views.at(-1)?.group).toBe("type"));
  expect(await screen.findByText("Văn bản (2)")).toBeTruthy();
  choose("Không nhóm");
  await waitFor(() => expect(screen.queryByText("Văn bản (2)")).toBeNull());
});

it("chọn cột ở menu của hàng tiêu đề và đổi chỗ bằng cách kéo", async () => {
  const { ipc } = start();
  ipc.itemDetails = vi.fn(async () => ({ dimensions: "64 x 32", author: "An" }));
  await screen.findByText("a.txt");
  expect(headers()).toEqual(["Tên", "Sửa lần cuối", "Loại", "Dung lượng"]);
  toggle("Kích thước ảnh");
  toggle("Loại");
  expect(headers()).toEqual(["Tên", "Sửa lần cuối", "Dung lượng", "Kích thước ảnh"]);
  await waitFor(() => expect(screen.getAllByText("64 x 32").length).toBe(3));
  fireEvent.mouseDown(column("Kích thước ảnh"), { button: 0 });
  fireEvent.mouseUp(column("Sửa lần cuối"));
  expect(headers()).toEqual(["Tên", "Kích thước ảnh", "Sửa lần cuối", "Dung lượng"]);
  expect(JSON.parse(localStorage.getItem("sfe.prefs")!).columns.map((c: { id: string }) => c.id)).toEqual(["dimensions", "modified", "size"]);
});

it("kéo cạnh cột thì đổi bề rộng", async () => {
  start();
  await screen.findByText("a.txt");
  const grip = column("Dung lượng").querySelector(".grip")!;
  fireEvent.mouseDown(grip, { button: 0, clientX: 500 });
  fireEvent.mouseMove(window, { clientX: 460 });
  fireEvent.mouseUp(window);
  expect(JSON.parse(localStorage.getItem("sfe.prefs")!).columns.at(-1)).toEqual({ id: "size", width: 144 });
});

it("mỗi thư mục nhớ kiểu xem riêng", async () => {
  start(["con", "a.txt"], ["con"]);
  await screen.findByText("a.txt");
  choose("Ô");
  const table = () => screen.getByRole("grid");
  const folder = () => screen.getByRole("row", { name: /^con/ });
  fireEvent.click(folder());
  fireEvent.doubleClick(folder());
  await waitFor(() => expect(table().dataset.layout).toBe("details"));
  choose("Icon lớn");
  fireEvent.click(screen.getByRole("button", { name: "Quay lại" }));
  await waitFor(() => expect(table().dataset.layout).toBe("tiles"));
});
