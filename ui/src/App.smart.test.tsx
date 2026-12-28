import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

const none = { files: [], complete: true };

async function searching(text: string) {
  const ipc = fakeIpc(["a.txt"]);
  ipc.findInImages = vi.fn(async () => none);
  ipc.meaningSearch = vi.fn(async () => none);
  render(<App ipc={ipc} initialPath="C:\x" />);
  await screen.findByText("a.txt");
  fireEvent.keyDown(document.body, { key: "k", ctrlKey: true });
  fireEvent.change(await screen.findByRole("searchbox", { name: /^Tìm trong/ }), { target: { value: text } });
  return ipc;
}

it("câu thường hiện thành điều kiện, bấm mới đổi câu tìm", async () => {
  await searching("ảnh lớn hơn 10MB");
  const chips = await screen.findByRole("group", { name: "App hiểu câu này là" });
  fireEvent.click(within(chips).getByRole("button", { name: "Tìm theo cách hiểu này" }));
  const box = screen.getByRole<HTMLInputElement>("searchbox", { name: /^Tìm trong/ });
  await waitFor(() => expect(box.value).toMatch(/ext:.*jpg/));
  expect(box.value).toContain("size:>10mb");
});

it("tìm chữ trong ảnh và tìm theo nghĩa gọi đúng việc", async () => {
  const ipc = await searching("hop dong");
  fireEvent.click(await screen.findByRole("button", { name: "Tìm chữ trong ảnh" }));
  await waitFor(() => expect(ipc.findInImages).toHaveBeenCalledWith("hop dong", "C:\\x"));
  fireEvent.click(screen.getByRole("button", { name: "Đóng kết quả này" }));
  fireEvent.click(await screen.findByRole("button", { name: "Tìm theo nghĩa" }));
  await waitFor(() => expect(ipc.meaningSearch).toHaveBeenCalledWith("hop dong", "C:\\x"));
});

it("khung chi tiết tóm tắt file có chữ khi bấm", async () => {
  const ipc = fakeIpc(["a.txt"]);
  ipc.summarize = vi.fn(async () => ({ lines: ["Ý chính."], byModel: false }));
  render(<App ipc={ipc} initialPath="C:\x" />);
  fireEvent.click(await screen.findByText("a.txt"));
  fireEvent.click(await screen.findByRole("button", { name: "Tóm tắt" }));
  expect(await screen.findByText("Ý chính.")).toBeTruthy();
});

it("dọn thư mục chỉ làm những mục còn được chọn, sau khi bấm Áp dụng", async () => {
  const ipc = fakeIpc(["a.txt"]);
  ipc.cleanupSuggest = vi.fn(async () => [
    { name: "cu.exe", folder: null, reason: "Bộ cài cũ", size: 5 },
    { name: "x.jpg", folder: "Ảnh", reason: "Ảnh cũ", size: 9 },
  ]);
  ipc.cleanupApply = vi.fn(async () => ({ message: "Đã dọn 1 mục", names: [], undoable: true }));
  render(<App ipc={ipc} initialPath="C:\x" />);
  await screen.findByText("a.txt");
  fireEvent.keyDown(document.body, { key: "p", ctrlKey: true, shiftKey: true });
  const box = await screen.findByRole("combobox");
  fireEvent.change(box, { target: { value: "don thu muc" } });
  fireEvent.keyDown(box, { key: "Enter" });
  const dialog = await screen.findByRole("dialog", { name: "Dọn thư mục" });
  fireEvent.click(await within(dialog).findByRole("checkbox", { name: "cu.exe" }));
  expect(ipc.cleanupApply).not.toHaveBeenCalled();
  fireEvent.click(within(dialog).getByRole("button", { name: /Áp dụng/ }));
  await waitFor(() => expect(ipc.cleanupApply).toHaveBeenCalledWith(expect.any(Number), ["x.jpg"]));
});
