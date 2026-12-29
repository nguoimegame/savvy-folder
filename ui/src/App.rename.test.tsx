import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

function start() {
  const ipc = fakeIpc(["a.txt", "b.txt", "c.txt"]);
  ipc.fileRename = vi.fn(ipc.fileRename);
  ipc.fileRenameMany = vi.fn(ipc.fileRenameMany);
  ipc.fileNewFrom = vi.fn(ipc.fileNewFrom);
  ipc.fileProperties = vi.fn(ipc.fileProperties);
  ipc.cutIds = vi.fn(async () => [1]);
  ipc.newTypes = async () => [{ ext: "docx", label: "Tài liệu Word" }];
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  return { ipc };
}
const rowOf = (name: string) => screen.getByRole("row", { name: new RegExp(`(^| )${name}`) });
const press = (key: string, more = {}) => fireEvent.keyDown(document.body, { key, ...more });
const box = () => screen.getByRole("textbox", { name: "Tên mới" }) as HTMLInputElement;

it("F2 khi chọn nhiều mục đổi tên cả nhóm", async () => {
  const { ipc } = start();
  await screen.findByText("a.txt");
  fireEvent.click(rowOf("a\\.txt"));
  fireEvent.click(rowOf("c\\.txt"), { ctrlKey: true });
  press("F2");
  fireEvent.change(box(), { target: { value: "Ảnh.txt" } });
  fireEvent.keyDown(box(), { key: "Enter" });
  expect(ipc.fileRenameMany).toHaveBeenCalledWith(1, [0, 2], 0, "Ảnh.txt");
});

it("Tab khi không đổi gì thì sang đổi tên mục kế; Shift Tab về mục trước", async () => {
  const { ipc } = start();
  await screen.findByText("a.txt");
  fireEvent.click(rowOf("a\\.txt"));
  press("F2");
  fireEvent.keyDown(box(), { key: "Tab" });
  expect(box().value).toBe("b.txt");
  fireEvent.keyDown(box(), { key: "Tab", shiftKey: true });
  expect(box().value).toBe("a.txt");
  expect(ipc.fileRename).not.toHaveBeenCalled();
});

it("menu Mới có loại file của máy; mục đã Cắt bị làm mờ; Alt Enter mở Thuộc tính", async () => {
  const { ipc } = start();
  await screen.findByText("a.txt");
  await waitFor(() => expect(rowOf("b\\.txt").classList.contains("cut")).toBe(true));
  expect(rowOf("a\\.txt").classList.contains("cut")).toBe(false);
  fireEvent.click(rowOf("a\\.txt"));
  press("Enter", { altKey: true });
  expect(ipc.fileProperties).toHaveBeenCalledWith(1, [0]);
  fireEvent.click(screen.getByRole("button", { name: "Tài liệu Word" }));
  expect(ipc.fileNewFrom).toHaveBeenCalledWith(1, "docx", "Tài liệu Word");
});

it("Ctrl Shift C chép đường dẫn trong ngoặc kép", async () => {
  start();
  const writeText = vi.fn(async () => {});
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
  await screen.findByText("a.txt");
  fireEvent.click(rowOf("a\\.txt"));
  press("C", { ctrlKey: true, shiftKey: true });
  await waitFor(() => expect(writeText).toHaveBeenCalledWith('"C:\\x\\a.txt"'));
});
