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
