import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import { App } from "./App";
import type { ListEvent, Row, View } from "./ipc";
import { fakeIpc } from "./listing/fakeIpc";

afterEach(() => localStorage.clear());

function start(names = ["anh.jpg", "ghi.txt"], extra: Partial<Row>[] = []) {
  const ipc = fakeIpc(names);
  const views: View[] = [];
  let tell!: (e: ListEvent) => void;
  const openDir = ipc.openDir;
  ipc.openDir = (path, view, on) => (views.push(view), (tell = on), openDir(path, view, on));
  const setView = ipc.setView;
  ipc.setView = (session, view) => (views.push(view), setView(session, view));
  const rows = ipc.rows;
  ipc.rows = async (...args) => {
    const page = await rows(...args);
    return { ...page, rows: page.rows.map((r) => ({ ...r, ...extra[r.id] })) };
  };
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  return { ipc, views, tell: (e: ListEvent) => tell(e) };
}
const settings = () => {
  fireEvent.click(screen.getByRole("button", { name: "Cài đặt" }));
  fireEvent.click(screen.getByRole("tab", { name: "Hiển thị" }));
};

it("thư mục đổi trên đĩa thì tổng số mục đổi theo, không mở lại phiên", async () => {
  const { views, tell, ipc } = start();
  await screen.findByText("anh.jpg");
  const page = ipc.rows;
  ipc.rows = async (...args) => {
    const now = await page(...args);
    return { ...now, version: 100, total: 1, rows: now.rows.slice(0, 1) };
  };
  await act(async () => tell({ type: "changed", version: 100, total: 1 }));
  await waitFor(() => expect(screen.queryByText("ghi.txt")).toBeNull());
  expect(screen.getByText("anh.jpg")).toBeTruthy();
  expect(screen.getByText("1 mục")).toBeTruthy();
  expect(views).toHaveLength(1);
});

it("bấm cột Loại thì sắp theo loại", async () => {
  const { views } = start();
  await screen.findByText("anh.jpg");
  fireEvent.click(screen.getByRole("button", { name: /^Loại/ }));
  await waitFor(() => expect(views.at(-1)!.key).toBe("type"));
});

it("ẩn đuôi file chỉ đổi chữ hiện ra, và được nhớ", async () => {
  start(["anh.jpg", "Thư mục.v2"], [{}, { kind: "folder", ext: "" }]);
  await screen.findByText("anh.jpg");
  settings();
  fireEvent.click(screen.getByRole("checkbox", { name: "Ẩn đuôi file" }));
  expect(screen.getByText("anh")).toBeTruthy();
  expect(screen.getByText("Thư mục.v2")).toBeTruthy();
  expect(JSON.parse(localStorage.getItem("sfe.prefs")!).hideExt).toBe(true);
});

it("công tắc file hệ thống được gửi cùng cách xem", async () => {
  const { views } = start();
  await screen.findByText("anh.jpg");
  settings();
  fireEvent.click(screen.getByRole("checkbox", { name: "Hiện file hệ thống" }));
  await waitFor(() => expect(views.at(-1)!.showSystem).toBe(true));
});

it("mục trong OneDrive có biểu tượng trạng thái", async () => {
  start(["a.txt", "b.txt", "c.txt"], [{ sync: "cloud" }, { sync: "pinned" }, {}]);
  await screen.findByText("a.txt");
  expect(screen.getByRole("img", { name: "Chỉ trên mây" })).toBeTruthy();
  expect(screen.getByRole("img", { name: "Luôn giữ trên máy" })).toBeTruthy();
  expect(screen.queryByRole("img", { name: "Đã có trên máy" })).toBeNull();
});
