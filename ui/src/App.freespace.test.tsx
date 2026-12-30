import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

beforeEach(() => localStorage.clear());

const GB = 1024 ** 3;

function fake() {
  const ipc = fakeIpc(["a.txt"]);
  ipc.places = vi.fn(async () => ({ folders: [], pinned: [], drives: [{ path: "D:\\", free: 1, total: 10 }], wsl: [] }));
  ipc.freeSpaceScan = vi.fn(async () => ({
    junk: [
      { kind: "temp" as const, bytes: 2 * GB, running: false },
      { kind: "thumbnails" as const, bytes: 0, running: false },
      { kind: "reports" as const, bytes: GB, running: false },
    ],
    bin: 4 * GB,
    system: true,
  }));
  ipc.freeSpaceClean = vi.fn(async () => ({ bytes: 6 * GB, left: 3, binError: null }));
  ipc.freeSpaceSystem = vi.fn(async () => {});
  return ipc;
}

async function openFromDrive(ipc: ReturnType<typeof fake>) {
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  fireEvent.contextMenu(await screen.findByRole("button", { name: /^D:/ }));
  fireEvent.click(await screen.findByRole("menuitem", { name: "Giải phóng dung lượng…" }));
  return screen.findByRole("dialog", { name: "Giải phóng dung lượng" });
}

it("chọn sẵn file tạm, không chọn sẵn báo cáo lỗi và Thùng rác; loại rỗng không hiện", async () => {
  const ipc = fake();
  const dialog = await openFromDrive(ipc);
  expect(await within(dialog).findByRole("button", { name: "Xóa vĩnh viễn (2,0 GB)" })).toBeTruthy();
  expect(ipc.freeSpaceScan).toHaveBeenCalledWith("D:\\");
  const boxes = within(dialog).getAllByRole<HTMLInputElement>("checkbox").map((b) => [b.parentElement!.textContent, b.checked]);
  expect(boxes).toEqual([["File tạm", true], ["Báo cáo lỗi", false], ["Thùng rác", false]]);
  expect(ipc.freeSpaceClean).not.toHaveBeenCalled();
});

it("xóa đúng loại đã chọn, báo kết quả và đọc lại chỗ trống", async () => {
  const ipc = fake();
  const dialog = await openFromDrive(ipc);
  fireEvent.click(await within(dialog).findByRole("checkbox", { name: "Thùng rác" }));
  const before = vi.mocked(ipc.places).mock.calls.length;
  fireEvent.click(within(dialog).getByRole("button", { name: "Xóa vĩnh viễn (6,0 GB)" }));
  expect(ipc.freeSpaceClean).toHaveBeenCalledWith("D:\\", ["temp"], true);
  expect(await screen.findByText("Đã giải phóng 6,0 GB. 3 file đang được dùng nên còn lại.")).toBeTruthy();
  await waitFor(() => expect(vi.mocked(ipc.places).mock.calls.length).toBeGreaterThan(before));
});

it("bỏ chọn hết thì không xóa được; file hệ thống giao cho Windows", async () => {
  const ipc = fake();
  const dialog = await openFromDrive(ipc);
  fireEvent.click(await within(dialog).findByRole("checkbox", { name: "File tạm" }));
  expect(within(dialog).getByRole<HTMLButtonElement>("button", { name: "Xóa vĩnh viễn" }).disabled).toBe(true);
  fireEvent.click(within(dialog).getByRole("button", { name: "Dọn file hệ thống…" }));
  expect(ipc.freeSpaceSystem).toHaveBeenCalledWith("D:\\");
  expect(ipc.freeSpaceClean).not.toHaveBeenCalled();
});

it("bảng lệnh mở cho ổ của thư mục đang xem", async () => {
  const ipc = fake();
  render(<App ipc={ipc} initialPath={"c:\\x"} />);
  await screen.findByText("a.txt");
  fireEvent.keyDown(document.body, { key: "p", ctrlKey: true, shiftKey: true });
  const box = await screen.findByRole("combobox");
  fireEvent.change(box, { target: { value: "giai phong dung luong" } });
  fireEvent.keyDown(box, { key: "Enter" });
  await screen.findByRole("dialog", { name: "Giải phóng dung lượng" });
  expect(ipc.freeSpaceScan).toHaveBeenCalledWith("C:\\");
});

it("trình duyệt đang mở thì báo và không chọn sẵn", async () => {
  const ipc = fake();
  ipc.freeSpaceScan = vi.fn(async () => ({ junk: [{ kind: "chrome" as const, bytes: GB, running: false }, { kind: "edge" as const, bytes: GB, running: true }], bin: 0, system: false }));
  const dialog = await openFromDrive(ipc);
  await within(dialog).findByRole("button", { name: "Xóa vĩnh viễn (1,0 GB)" });
  expect(within(dialog).getByRole("row", { name: /Bộ đệm Edge Đang mở, nên đóng trước khi dọn/ })).toBeTruthy();
  fireEvent.click(within(dialog).getByRole("checkbox", { name: "Bộ đệm Edge" }));
  fireEvent.click(within(dialog).getByRole("button", { name: "Xóa vĩnh viễn (2,0 GB)" }));
  expect(ipc.freeSpaceClean).toHaveBeenCalledWith("D:\\", ["chrome", "edge"], false);
});
