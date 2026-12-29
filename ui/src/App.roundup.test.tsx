import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import type { RoundupItem } from "./ipc";
import { fakeIpc } from "./listing/fakeIpc";

const item = (name: string, kind: RoundupItem["kind"], more: Partial<RoundupItem> = {}): RoundupItem => ({ name, kind, size: 1024, modifiedMs: 0, usedMs: 0, kept: null, program: null, ...more });

function downloads(path: string) {
  const ipc = fakeIpc(["a.pdf"]);
  ipc.places = async () => ({ folders: [{ kind: "downloads", name: "Tải xuống", path: "C:\\Users\\x\\Downloads" }], pinned: [], drives: [], wsl: [] });
  ipc.roundupLook = vi.fn(async () => [
    item("ChromeSetup.exe", "installer", { program: "Google Chrome" }),
    item("a (1).pdf", "duplicate", { kept: "a.pdf" }),
    item("bao cao.docx", "oldVersion", { kept: "bao cao v2.docx" }),
    item("cu.zip", "unused"),
  ]);
  ipc.roundupApply = vi.fn(async () => ({ message: "Đã dọn 3 mục", names: [], undoable: true }));
  render(<App ipc={ipc} initialPath={path} />);
  return ipc;
}

it("tổng kết Tải xuống: chọn sẵn bộ cài và bản trùng, bấm mới xóa", async () => {
  const ipc = downloads("C:\\users\\x\\downloads");
  await screen.findByText("a.pdf");
  fireEvent.click(await screen.findByRole("button", { name: "Tổng kết" }));
  const dialog = await screen.findByRole("dialog", { name: "Tổng kết thư mục" });
  await within(dialog).findByText("Đã cài Google Chrome");
  const checked = () => within(dialog).getAllByRole<HTMLInputElement>("checkbox").filter((c) => c.checked).map((c) => c.labels![0].textContent);
  await waitFor(() => expect(checked()).toEqual(["Bộ cài: 1 file, 1,0 KB", "ChromeSetup.exe", "File trùng: 1 file, 1,0 KB", "a (1).pdf"]));
  fireEvent.click(within(dialog).getByRole("checkbox", { name: /^Lâu không dùng/ }));
  expect(ipc.roundupApply).not.toHaveBeenCalled();
  fireEvent.click(within(dialog).getByRole("button", { name: "Vào Thùng rác 3 file (3,0 KB)" }));
  await waitFor(() => expect(ipc.roundupApply).toHaveBeenCalledWith(expect.any(Number), ["ChromeSetup.exe", "a (1).pdf", "cu.zip"]));
  expect(await screen.findByText("Đã dọn 3 mục")).toBeTruthy();
});

it("thư mục khác không có nút Tổng kết", async () => {
  downloads("C:\\x");
  await screen.findByText("a.pdf");
  await new Promise((r) => setTimeout(r, 50));
  expect(screen.queryByRole("button", { name: "Tổng kết" })).toBeNull();
});
