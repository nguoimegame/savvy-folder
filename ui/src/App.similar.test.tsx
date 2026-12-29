import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

it("ảnh gần giống không chọn sẵn, chỉ bỏ tấm người dùng chọn", async () => {
  const ipc = fakeIpc(["a.jpg"]);
  ipc.findSimilar = vi.fn(async () => ({
    groups: [[{ path: "a.jpg", size: 9, width: 40, height: 30 }, { path: "b.jpg", size: 5, width: 20, height: 15 }]],
    complete: true,
  }));
  ipc.deleteDuplicates = vi.fn(async () => ({ message: "Đã xóa 1 mục", names: [], undoable: true }));
  render(<App ipc={ipc} initialPath="C:\x" />);
  await screen.findByText("a.jpg");
  fireEvent.keyDown(document.body, { key: "p", ctrlKey: true, shiftKey: true });
  const box = await screen.findByRole("combobox");
  fireEvent.change(box, { target: { value: "anh gan giong" } });
  fireEvent.keyDown(box, { key: "Enter" });
  const dialog = await screen.findByRole("dialog", { name: "Ảnh gần giống" });
  await within(dialog).findByRole("checkbox", { name: "a.jpg" });
  expect(within(dialog).getByRole<HTMLButtonElement>("button", { name: "Vào Thùng rác" }).disabled).toBe(true);
  fireEvent.click(within(dialog).getByRole("button", { name: "Chọn mọi tấm trừ tấm nên giữ" }));
  fireEvent.click(within(dialog).getByRole("button", { name: /Vào Thùng rác 1 file/ }));
  await waitFor(() => expect(ipc.deleteDuplicates).toHaveBeenCalledWith([[0, 1]]));
});
