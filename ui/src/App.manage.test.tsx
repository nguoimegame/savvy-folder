import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

beforeEach(() => localStorage.clear());

const done = { message: "Xong", names: [], undoable: false };

async function open(ipc = fakeIpc(["a.txt", "b.txt"])) {
  render(<App ipc={ipc} initialPath="C:\x" />);
  await screen.findByText("a.txt");
  return ipc;
}

async function command(name: string) {
  fireEvent.keyDown(document.body, { key: "p", ctrlKey: true, shiftKey: true });
  const box = await screen.findByRole("combobox");
  fireEvent.change(box, { target: { value: name } });
  fireEvent.keyDown(box, { key: "Enter" });
}

it("đặt nhãn cho mục đang chọn và hiện chấm màu", async () => {
  const ipc = fakeIpc(["a.txt"]);
  let labels: Record<string, string> = {};
  ipc.labels = async () => labels;
  ipc.setLabels = vi.fn(async () => void (labels = { "c:\\x\\a.txt": "red" }));
  await open(ipc);
  fireEvent.click(screen.getByText("a.txt"));
  fireEvent.click(await screen.findByRole("button", { name: "Nhãn Đỏ" }));
  await waitFor(() => expect(ipc.setLabels).toHaveBeenCalledWith(expect.any(Number), [expect.any(Number)], "red"));
  expect(await screen.findByRole("img", { name: "Có nhãn" })).toBeTruthy();
});

it("file trùng: chọn sẵn mọi bản trừ bản đầu, bấm mới xóa", async () => {
  const ipc = fakeIpc(["a.txt"]);
  ipc.findDuplicates = vi.fn(async () => ({ groups: [{ size: 10, files: ["a.txt", "c\\a.txt"] }], complete: true }));
  ipc.deleteDuplicates = vi.fn(async () => done);
  await open(ipc);
  await command("tim file trung");
  const dialog = await screen.findByRole("dialog", { name: "File trùng" });
  const apply = await within(dialog).findByRole("button", { name: /Vào Thùng rác 1 file/ });
  expect(ipc.deleteDuplicates).not.toHaveBeenCalled();
  fireEvent.click(apply);
  await waitFor(() => expect(ipc.deleteDuplicates).toHaveBeenCalledWith([[0, 1]]));
});

it("so sánh hai khung rồi chép dòng đã chọn sang phải", async () => {
  const ipc = fakeIpc(["a.txt"]);
  ipc.compareFolders = vi.fn(async () => ({ diffs: [{ rel: "moi.txt", status: "onlyLeft" as const, isFolder: false, leftSize: 1, rightSize: null }], complete: true }));
  ipc.syncFolders = vi.fn(async () => done);
  await open(ipc);
  fireEvent.keyDown(document.body, { key: "d", ctrlKey: true, shiftKey: true });
  await screen.findByRole("region", { name: "Khung thứ hai" });
  await command("so sanh hai khung");
  const dialog = await screen.findByRole("dialog", { name: "So sánh hai thư mục" });
  fireEvent.click(await within(dialog).findByRole("checkbox", { name: "moi.txt" }));
  fireEvent.click(within(dialog).getByRole("button", { name: /Chép sang phải/ }));
  await waitFor(() => expect(ipc.syncFolders).toHaveBeenCalledWith("C:\\x", "C:\\x", ["moi.txt"]));
});

it("giá tạm gom mục rồi chuyển vào thư mục đang mở", async () => {
  const ipc = fakeIpc(["a.txt"]);
  ipc.rowPath = async () => "D:\\khac\\a.txt";
  ipc.fileDrop = vi.fn(async () => done);
  await open(ipc);
  fireEvent.click(screen.getByText("a.txt"));
  await command("them vao gia tam");
  const shelf = await screen.findByRole("region", { name: "Giá tạm" });
  fireEvent.click(within(shelf).getByRole("button", { name: "Chuyển vào đây" }));
  await waitFor(() => expect(ipc.fileDrop).toHaveBeenCalledWith(["D:\\khac\\a.txt"], { session: expect.any(Number) }, "move"));
  await waitFor(() => expect(screen.queryByRole("region", { name: "Giá tạm" })).toBeNull());
});

it("xem phẳng là tìm mọi file, xem nhãn gọi lệnh nhãn", async () => {
  const ipc = fakeIpc(["a.txt"]);
  ipc.labelled = vi.fn(async () => ({ files: [], complete: true }));
  await open(ipc);
  await command("xem phang");
  const box = await screen.findByRole<HTMLInputElement>("searchbox", { name: /^Tìm trong/ });
  await waitFor(() => expect(box.value).toBe("file:"));
  await command("muc co nhan");
  await waitFor(() => expect(ipc.labelled).toHaveBeenCalledWith("C:\\x", null));
});
