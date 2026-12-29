import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

it("gợi ý tên sửa được, chỉ đổi những dòng có tên mới", async () => {
  const ipc = fakeIpc(["scan.pdf"]);
  ipc.suggestNames = vi.fn(async (_session: number, ids: number[]) => [{ id: ids[0], name: "scan.pdf", suggested: "Hóa đơn.pdf" }]);
  ipc.fileRenameList = vi.fn(async () => ({ message: "", names: [], undoable: true }));
  render(<App ipc={ipc} initialPath="C:\x" />);
  fireEvent.click(await screen.findByText("scan.pdf"));
  fireEvent.keyDown(document.body, { key: "p", ctrlKey: true, shiftKey: true });
  const box = await screen.findByRole("combobox");
  fireEvent.change(box, { target: { value: "goi y ten" } });
  fireEvent.keyDown(box, { key: "Enter" });
  const dialog = await screen.findByRole("dialog", { name: "Gợi ý tên" });
  const input = await within(dialog).findByRole<HTMLInputElement>("textbox", { name: "Tên mới cho scan.pdf" });
  expect(input.value).toBe("Hóa đơn.pdf");
  fireEvent.change(input, { target: { value: "Điện tháng 3.pdf" } });
  expect(ipc.fileRenameList).not.toHaveBeenCalled();
  fireEvent.click(within(dialog).getByRole("button", { name: "Đổi tên 1 file" }));
  await waitFor(() => expect(ipc.fileRenameList).toHaveBeenCalledWith(expect.any(Number), [expect.any(Number)], ["Điện tháng 3.pdf"]));
});

it("menu chuột phải chỉ có lệnh gợi ý tên với file đọc được chữ", async () => {
  render(<App ipc={fakeIpc(["scan.pdf", "may.bin"])} initialPath="C:\x" />);
  fireEvent.contextMenu(await screen.findByText("scan.pdf"));
  expect(await screen.findByRole("menuitem", { name: "Gợi ý tên theo nội dung…" })).toBeTruthy();
  fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
  fireEvent.contextMenu(screen.getByText("may.bin"));
  await screen.findByRole("menuitem", { name: "Đổi tên" });
  expect(screen.queryByRole("menuitem", { name: "Gợi ý tên theo nội dung…" })).toBeNull();
});

it("nói rõ khi mới đọc được một phần các file đã chọn", async () => {
  const ipc = fakeIpc(["a.pdf", "b.pdf"]);
  ipc.suggestNames = async (_session: number, ids: number[]) => [{ id: ids[0], name: "a.pdf", suggested: null }];
  render(<App ipc={ipc} initialPath="C:\x" />);
  fireEvent.click(await screen.findByText("a.pdf"));
  fireEvent.click(screen.getByText("b.pdf"), { ctrlKey: true });
  fireEvent.keyDown(document.body, { key: "p", ctrlKey: true, shiftKey: true });
  const box = await screen.findByRole("combobox");
  fireEvent.change(box, { target: { value: "goi y ten" } });
  fireEvent.keyDown(box, { key: "Enter" });
  expect(await screen.findByText("Mới đọc 1 trong 2 file đã chọn.")).toBeTruthy();
});
