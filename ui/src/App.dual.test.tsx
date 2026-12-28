import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

function start() {
  const ipc = fakeIpc(["a.txt", "b.txt"]);
  const panes: [string, number][] = [];
  const openDir = ipc.openDir;
  ipc.openDir = (path, view, on, pane = 0) => (panes.push([path, pane]), openDir(path, view, on));
  ipc.rowPath = async (_session, id) => `C:\\x\\y\\${["a.txt", "b.txt"][id]}`;
  ipc.fileDrop = vi.fn(async () => ({ message: "xong", names: [], undoable: true }));
  ipc.fileDelete = vi.fn(async () => ({ message: "đã xóa", names: [], undoable: true }));
  render(<App ipc={ipc} initialPath="C:\x\y" />);
  return { ipc, panes };
}
const side = () => screen.queryByRole("region", { name: "Khung thứ hai" });
const press = (k: string, more = {}) => fireEvent.keyDown(document.body, { key: k, ...more });
const toggle = () => press("D", { ctrlKey: true, shiftKey: true });

it("Ctrl Shift D mở khung thứ hai ở cùng thư mục, mỗi khung một phiên riêng", async () => {
  const { panes } = start();
  await screen.findByText("a.txt");
  toggle();
  await waitFor(() => expect(panes).toContainEqual(["C:\\x\\y", 1]));
  await waitFor(() => expect(within(side()!).getByText("a.txt")).toBeTruthy());
  toggle();
  expect(side()).toBeNull();
});

it("F6 chép mục đang chọn sang khung kia, Shift F6 thì chuyển", async () => {
  const { ipc } = start();
  await screen.findByText("a.txt");
  toggle();
  await waitFor(() => expect(within(side()!).getByText("a.txt")).toBeTruthy());
  const main = screen.getAllByRole("grid")[0];
  fireEvent.click(within(main).getByText("b.txt"));
  press("F6");
  await waitFor(() => expect(ipc.fileDrop).toHaveBeenCalledWith(["C:\\x\\y\\b.txt"], { session: expect.any(Number) }, "copy"));
  press("F6", { shiftKey: true });
  await waitFor(() => expect(ipc.fileDrop).toHaveBeenLastCalledWith(["C:\\x\\y\\b.txt"], { session: expect.any(Number) }, "move"));
});

it("phím vào khung vừa bấm: Delete xóa mục của khung thứ hai, Backspace đi lên", async () => {
  const { ipc, panes } = start();
  await screen.findByText("a.txt");
  toggle();
  await waitFor(() => expect(within(side()!).getByText("a.txt")).toBeTruthy());
  fireEvent.pointerDown(within(side()!).getByText("a.txt"));
  fireEvent.click(within(side()!).getByText("a.txt"));
  press("Delete");
  await waitFor(() => expect(ipc.fileDelete).toHaveBeenCalledTimes(1));
  expect((ipc.fileDelete as ReturnType<typeof vi.fn>).mock.calls[0][1]).toEqual([0]);
  press("Backspace");
  await waitFor(() => expect(panes).toContainEqual(["C:\\x", 1]));
  expect(panes.filter(([, pane]) => pane === 0).every(([path]) => path === "C:\\x\\y")).toBe(true);
});
