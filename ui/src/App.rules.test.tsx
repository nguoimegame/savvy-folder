import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import type { SortRule } from "./ipc";
import { fakeIpc } from "./listing/fakeIpc";

const hits = [{ name: "a.txt", folder: "C:\\x\\Hóa đơn", reason: "Điện", size: 5 }];

it("thư mục có file khớp luật hiện nút, chỉ chuyển sau khi bấm Áp dụng", async () => {
  const ipc = fakeIpc(["a.txt"]);
  ipc.rulesPreview = vi.fn(async () => hits);
  ipc.rulesApply = vi.fn(async () => ({ message: "Đã chuyển 1 mục", names: [], undoable: true }));
  render(<App ipc={ipc} initialPath="C:\x" />);
  await screen.findByText("a.txt");
  fireEvent.click(await screen.findByRole("button", { name: "1 file khớp luật" }));
  const dialog = await screen.findByRole("dialog", { name: "Sắp xếp theo luật" });
  await within(dialog).findByRole("checkbox", { name: "a.txt" });
  expect(ipc.rulesApply).not.toHaveBeenCalled();
  fireEvent.click(within(dialog).getByRole("button", { name: /Áp dụng/ }));
  await waitFor(() => expect(ipc.rulesApply).toHaveBeenCalledWith(expect.any(Number), ["a.txt"]));
});

it("thêm luật trong Cài đặt lấy thư mục đang mở làm nguồn", async () => {
  const ipc = fakeIpc(["a.txt"]);
  ipc.setSortRules = vi.fn(async (_rules: SortRule[]) => {});
  render(<App ipc={ipc} initialPath="C:\x" />);
  await screen.findByText("a.txt");
  fireEvent.click(screen.getByRole("button", { name: "Cài đặt" }));
  fireEvent.click(await screen.findByRole("tab", { name: "Luật sắp xếp" }));
  fireEvent.change(await screen.findByRole("textbox", { name: "Tên luật" }), { target: { value: "Điện" } });
  fireEvent.change(screen.getByRole("textbox", { name: "Đuôi file" }), { target: { value: "pdf" } });
  fireEvent.change(screen.getByRole("textbox", { name: "Chuyển vào" }), { target: { value: "Hóa đơn" } });
  fireEvent.click(screen.getByRole("button", { name: "Thêm luật" }));
  await waitFor(() => expect(ipc.setSortRules).toHaveBeenCalledWith([{ name: "Điện", folder: "C:\\x", ext: "pdf", nameHas: "", textHas: "", fromSite: "", olderDays: 0, dest: "Hóa đơn" }]));
});
