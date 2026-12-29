import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

it("so bản cũ với bản mới nhất rồi bỏ bản đã chọn", async () => {
  const ipc = fakeIpc(["a.docx"]);
  ipc.findVersions = vi.fn(async () => ({
    groups: [[{ name: "a v2.docx", size: 9, modifiedMs: 2 }, { name: "a.docx", size: 5, modifiedMs: 1 }]],
  }));
  ipc.diffVersions = vi.fn(async () => ({ lines: [{ mark: "+", text: "dòng mới" }], cut: false, identical: false }));
  ipc.deleteDuplicates = vi.fn(async () => ({ message: "Đã xóa 1 mục", names: [], undoable: true }));
  render(<App ipc={ipc} initialPath="C:\x" />);
  await screen.findByText("a.docx");
  fireEvent.keyDown(document.body, { key: "p", ctrlKey: true, shiftKey: true });
  const box = await screen.findByRole("combobox");
  fireEvent.change(box, { target: { value: "phien ban tai lieu" } });
  fireEvent.keyDown(box, { key: "Enter" });
  const dialog = await screen.findByRole("dialog", { name: "Phiên bản tài liệu" });
  fireEvent.click(await within(dialog).findByRole("button", { name: "So a.docx với bản mới nhất" }));
  expect(await within(dialog).findByText("+ dòng mới")).toBeTruthy();
  expect(ipc.diffVersions).toHaveBeenCalledWith(0, 1, 0);
  fireEvent.click(within(dialog).getByRole("checkbox", { name: "a.docx" }));
  fireEvent.click(within(dialog).getByRole("button", { name: /Vào Thùng rác 1 file/ }));
  await waitFor(() => expect(ipc.deleteDuplicates).toHaveBeenCalledWith([[0, 1]]));
});
