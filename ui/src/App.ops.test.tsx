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

describe("đổi tên tại chỗ và tạo mới", () => {
  const box = () => screen.getByRole("textbox", { name: "Tên mới" }) as HTMLInputElement;
  const rename = async (names = ["báo cáo.docx"], folders: string[] = []) => {
    const made = await open(names, folders);
    const spy = vi.spyOn(made.ipc, "fileRename").mockResolvedValue(done({ message: "Đã đổi tên" }));
    select(names[0]);
    key("F2");
    return { ...made, spy };
  };

  it("F2 sửa, bôi sẵn phần trước đuôi, Enter lưu một lần", async () => {
    const { spy } = await rename();
    expect([box().value, box().selectionStart, box().selectionEnd]).toEqual(["báo cáo.docx", 0, 7]);
    fireEvent.change(box(), { target: { value: "mới.docx" } });
    const input = box();
    key("Enter", {}, input);
    fireEvent.blur(input);
    expect(spy).toHaveBeenCalledExactlyOnceWith(1, 0, "mới.docx");
    expect(screen.queryByRole("textbox", { name: "Tên mới" })).toBeNull();
  });

  it("thư mục và tên bắt đầu bằng dấu chấm thì bôi cả tên", async () => {
    await rename([".gitignore"]);
    expect(box().selectionEnd).toBe(10);
  });

  it("Esc bỏ, không gọi lệnh và không bỏ chọn", async () => {
    const { spy } = await rename();
    fireEvent.change(box(), { target: { value: "khác" } });
    key("Escape", {}, box());
    expect(screen.queryByRole("textbox", { name: "Tên mới" })).toBeNull();
    expect(spy).not.toHaveBeenCalled();
    expect(rowOf("báo cáo.docx").getAttribute("aria-selected")).toBe("true");
  });

  it("tên không đổi thì không gọi lệnh", async () => {
    const { spy } = await rename();
    fireEvent.blur(box());
    expect(spy).not.toHaveBeenCalled();
  });

  it("đổi tên lỗi thì giữ tên cũ và ghi lý do", async () => {
    const { spy } = await rename();
    spy.mockResolvedValue(done({ message: "Đã có mục tên này.", undoable: false }));
    fireEvent.change(box(), { target: { value: "trùng" } });
    key("Enter", {}, box());
    expect(await screen.findByText("Đã có mục tên này.")).toBeTruthy();
    expect(await screen.findByText("báo cáo.docx", { selector: "span" })).toBeTruthy();
  });

  it("thư mục mới vào đổi tên ngay", async () => {
    const { ipc } = await open(["f0", "Thư mục mới"], ["Thư mục mới"]);
    const spy = vi.spyOn(ipc, "fileNew").mockResolvedValue(done({ message: "Đã tạo mục mới", names: ["Thư mục mới"] }));
    ipc.findIds = async () => [1];
    key("n", { ctrlKey: true, shiftKey: true });
    expect(spy).toHaveBeenCalledExactlyOnceWith(1, true);
    await waitFor(() => expect(box().value).toBe("Thư mục mới"));
  });

  it("bấm phải vùng trống mở menu của app", async () => {
    const { paste, menu } = await open();
    select("f0");
    fireEvent.contextMenu(document.querySelector(".scroller")!);
    expect(menu).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("menuitem", { name: "Dán" }));
    expect(paste).toHaveBeenCalledExactlyOnceWith(1);
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("thư mục trống cũng mở được menu, Esc đóng", async () => {
    const { ipc } = await open([]);
    const spy = vi.spyOn(ipc, "fileNew");
    fireEvent.contextMenu(await screen.findByText("Thư mục này đang trống"));
    fireEvent.click(screen.getByRole("menuitem", { name: "Tệp văn bản mới" }));
    expect(spy).toHaveBeenCalledExactlyOnceWith(1, false);
    fireEvent.contextMenu(screen.getByText("Thư mục này đang trống"));
    key("Escape", {}, screen.getByRole("menu"));
    expect(screen.queryByRole("menu")).toBeNull();
  });
});
