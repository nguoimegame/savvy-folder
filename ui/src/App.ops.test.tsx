import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { App } from "./App";
import type { OpSummary } from "./ipc";
import { fakeIpc } from "./listing/fakeIpc";

const done = (over: Partial<OpSummary> = {}): OpSummary => ({ message: "Đã xóa 1 mục", names: [], undoable: true, ...over });
const rowOf = (name: string) => screen.getByRole("row", { name: new RegExp(`^${name}`) });
const key = (k: string, init: KeyboardEventInit = {}, on: Element = document.body) => fireEvent.keyDown(on, { key: k, ...init });
const button = (name: string) => screen.getByRole("button", { name }) as HTMLButtonElement;

async function open(names = ["f0", "f1"], folders: string[] = []) {
  const ipc = fakeIpc(names, { folders });
  const spies = {
    remove: vi.spyOn(ipc, "fileDelete").mockResolvedValue(done()),
    copy: vi.spyOn(ipc, "fileClipboard"),
    paste: vi.spyOn(ipc, "filePaste"),
    pasteInto: vi.spyOn(ipc, "filePasteInto"),
    undo: vi.spyOn(ipc, "fileUndo"),
    menu: vi.spyOn(ipc, "showContextMenu"),
  };
  render(<App ipc={ipc} initialPath="C:\x" />);
  if (names.length) await screen.findByText(names[0]);
  return { ipc, ...spies };
}
const select = (name: string) => fireEvent.click(rowOf(name));

describe("lệnh thao tác file", () => {
  it("Delete xóa mục đang chọn rồi đọc lại", async () => {
    const { ipc, remove } = await open();
    select("f1");
    key("Delete");
    expect(remove).toHaveBeenCalledExactlyOnceWith(1, [1]);
    await waitFor(() => expect(ipc.opened).toBe(2));
    expect(await screen.findByText("Đã xóa 1 mục")).toBeTruthy();
  });

  it("không chạy khi đang gõ hoặc con trỏ ở khung Chi tiết", async () => {
    const spies = await open();
    select("f0");
    const places = [screen.getByRole("searchbox", { name: "Lọc theo tên" }), screen.getByRole("complementary", { name: "Chi tiết" })];
    for (const on of places) {
      key("Delete", {}, on);
      for (const k of ["c", "x", "v", "z"]) key(k, { ctrlKey: true }, on);
    }
    for (const spy of [spies.remove, spies.copy, spies.paste, spies.undo]) expect(spy).not.toHaveBeenCalled();
  });

  it("bỏ qua Shift Delete và phím giữ lặp lại", async () => {
    const { remove, paste } = await open();
    select("f0");
    key("Delete", { shiftKey: true });
    key("Delete", { repeat: true });
    key("v", { ctrlKey: true, repeat: true });
    expect(remove).not.toHaveBeenCalled();
    expect(paste).not.toHaveBeenCalled();
  });

  it("Ctrl C, Ctrl X, Ctrl V", async () => {
    const { copy, paste } = await open();
    select("f0");
    key("c", { ctrlKey: true });
    key("x", { ctrlKey: true });
    key("v", { ctrlKey: true });
    expect(copy.mock.calls).toEqual([
      [1, [0], false],
      [1, [0], true],
    ]);
    expect(paste).toHaveBeenCalledExactlyOnceWith(1);
  });

  it("thanh trạng thái có nút Hoàn tác", async () => {
    const { undo } = await open();
    select("f0");
    key("Delete");
    fireEvent.click(await screen.findByRole("button", { name: "Hoàn tác" }));
    expect(undo).toHaveBeenCalledOnce();
  });

  it("nút trên thanh lệnh mờ khi chưa chọn", async () => {
    await open();
    for (const name of ["Cắt", "Chép", "Đổi tên", "Xóa"]) expect(button(name).disabled).toBe(true);
    expect(button("Dán").disabled).toBe(false);
    select("f0");
    for (const name of ["Cắt", "Chép", "Đổi tên", "Xóa"]) expect(button(name).disabled).toBe(false);
  });

  it("Delete chọn từ menu Windows chạy lệnh của app", async () => {
    const { remove, menu } = await open();
    menu.mockResolvedValue("delete");
    fireEvent.contextMenu(rowOf("f1"));
    await waitFor(() => expect(remove).toHaveBeenCalledExactlyOnceWith(1, [1]));
  });

  it("Paste trên một thư mục trong menu dán vào thư mục đó", async () => {
    const { pasteInto, menu } = await open(["kho", "f1"], ["kho"]);
    menu.mockResolvedValue("paste");
    fireEvent.contextMenu(rowOf("kho"));
    await waitFor(() => expect(pasteInto).toHaveBeenCalledExactlyOnceWith(1, 0));
  });

  it("lỗi thì báo, vẫn đọc lại và không gọi lại", async () => {
    const { ipc, remove } = await open();
    remove.mockRejectedValue({ code: "io", message: "Thao tác file gặp lỗi." });
    select("f0");
    key("Delete");
    expect(await screen.findByText("Thao tác file gặp lỗi.")).toBeTruthy();
    await waitFor(() => expect(ipc.opened).toBe(2));
    expect(remove).toHaveBeenCalledOnce();
  });
});
