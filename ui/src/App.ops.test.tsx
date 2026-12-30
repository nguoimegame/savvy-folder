import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";
import type { OpSummary, SpaceRow, Tile } from "./ipc";
import { fakeIpc } from "./listing/fakeIpc";

/** Right-click and open the Windows context menu. */
const windowsMenu = (on: Element) => {
  fireEvent.contextMenu(on);
  fireEvent.click(screen.getByRole("menuitem", { name: "Menu Windows đầy đủ…" }));
};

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
    const { ipc, undo } = await open();
    select("f0");
    key("Delete");
    // After delete, the folder refreshes to session 2; wait so the result does not depend on speed.
    await waitFor(() => expect(ipc.opened).toBe(2));
    await act(async () => {});
    fireEvent.click(await screen.findByRole("button", { name: "Hoàn tác" }));
    // Include the current session so only names in this folder are reselected.
    expect(undo).toHaveBeenCalledExactlyOnceWith(2);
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
    windowsMenu(rowOf("f1"));
    await waitFor(() => expect(remove).toHaveBeenCalledExactlyOnceWith(1, [1]));
  });

  it("Paste trên một thư mục trong menu dán vào thư mục đó", async () => {
    const { pasteInto, menu } = await open(["kho", "f1"], ["kho"]);
    menu.mockResolvedValue("paste");
    windowsMenu(rowOf("kho"));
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

describe("lệnh trong kết quả tìm kiếm", () => {
  const search = async () => {
    const made = await open(["f0", "f1"]);
    key("k", { ctrlKey: true });
    const box = await screen.findByRole("searchbox", { name: /^Tìm trong/ });
    fireEvent.change(box, { target: { value: "f" } });
    await screen.findByRole("grid", { name: "Kết quả tìm kiếm" });
    fireEvent.click(await screen.findByRole("row", { name: /^f0/ }));
    (document.activeElement as HTMLElement).blur();
    return made;
  };

  it("xóa và chép được, dán vào thư mục đang tìm, không tạo mới", async () => {
    const { ipc, remove, copy, paste } = await search();
    const pasteAt = vi.spyOn(ipc, "filePasteAt");
    for (const name of ["Cắt", "Chép", "Đổi tên", "Xóa"]) expect(button(name).disabled).toBe(false);
    expect(button("Dán").disabled).toBe(false);
    key("v", { ctrlKey: true });
    key("Delete");
    key("c", { ctrlKey: true });
    expect(paste).not.toHaveBeenCalled();
    expect(pasteAt).toHaveBeenCalledExactlyOnceWith("C:\\x");
    expect(remove).toHaveBeenCalledExactlyOnceWith(1001, [0]);
    expect(copy).toHaveBeenCalledExactlyOnceWith(1001, [0], false);
  });

  it("Paste chọn từ menu thì báo, không dán", async () => {
    const { menu, paste, pasteInto } = await search();
    menu.mockResolvedValue("paste");
    windowsMenu(rowOf("f0"));
    expect(await screen.findByText("Hãy dán ở Danh sách.")).toBeTruthy();
    expect(paste).not.toHaveBeenCalled();
    expect(pasteInto).not.toHaveBeenCalled();
  });
});

describe("lệnh trên Bản đồ", () => {
  beforeEach(() => {
    const ctx = new Proxy({ measureText: () => ({ width: 0 }) } as Record<string, unknown>, {
      get: (target, name: string) => target[name] ?? (() => {}),
    });
    vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation((() => ctx) as never);
  });
  afterEach(() => vi.restoreAllMocks());

  const tile = (id: number, x: number): Tile => ({ id, kind: "file", x, y: 0, w: 100, h: 100, depth: 1, name: `t${id}`, ext: "mp4", size: 1, files: 1, unreadable: false });
  const row = (id: number): SpaceRow => ({ id, name: `t${id}`, ext: "mp4", kind: "file", size: 1, files: 1, modifiedMs: 0, unreadable: false });
  const settle = () => act(async () => new Promise((resolve) => setTimeout(resolve, 20)));

  const map = async () => {
    const made = await open(["f0"]);
    vi.spyOn(made.ipc, "spaceTiles").mockResolvedValue({ version: 1, focus: row(99), tiles: [tile(1, 0), tile(99, 100)] });
    vi.spyOn(made.ipc, "spaceRow").mockImplementation(async (_s, id) => row(id));
    const space = {
      remove: vi.spyOn(made.ipc, "spaceDelete").mockResolvedValue(done()),
      copy: vi.spyOn(made.ipc, "spaceClipboard"),
      menu: vi.spyOn(made.ipc, "spaceMenu"),
    };
    fireEvent.click(button("Bản đồ"));
    await settle();
    const canvas = screen.getByRole("application", { name: "Bản đồ dung lượng" });
    const click = (x: number) => act(async () => void fireEvent.click(canvas, { clientX: x, clientY: 50, detail: 1 }));
    return { ...made, space, canvas, click };
  };

  it("xóa và chép ô đang chọn, đổi tên qua hộp thoại, dán vào thư mục đang xem", async () => {
    const { ipc, space, canvas, click, remove } = await map();
    const rename = vi.spyOn(ipc, "spaceRename");
    const pasteAt = vi.spyOn(ipc, "filePasteAt");
    await click(50);
    expect(button("Xóa").disabled).toBe(false);
    expect(button("Đổi tên").disabled).toBe(false);
    expect(button("Dán").disabled).toBe(false);
    key("v", { ctrlKey: true }, canvas);
    await settle();
    expect(pasteAt).toHaveBeenCalledExactlyOnceWith("C:\\x");
    key("c", { ctrlKey: true }, canvas);
    key("Delete", {}, canvas);
    expect(space.copy).toHaveBeenCalledExactlyOnceWith(1, 1, false);
    expect(space.remove).toHaveBeenCalledExactlyOnceWith(1, 1);
    expect(remove).not.toHaveBeenCalled();
    await settle();
    key("F2", {}, canvas);
    const box = screen.getByRole("textbox", { name: "Tên mới" }) as HTMLInputElement;
    fireEvent.change(box, { target: { value: "moi.mp4" } });
    fireEvent.submit(box.closest("form")!);
    expect(rename).toHaveBeenCalledExactlyOnceWith(1, 1, "moi.mp4");
  });

  it("thư mục đang xem không xóa được", async () => {
    const { space, canvas, click } = await map();
    await click(150);
    expect(button("Xóa").disabled).toBe(true);
    key("Delete", {}, canvas);
    expect(space.remove).not.toHaveBeenCalled();
  });

  it("Delete chọn từ menu Windows chạy lệnh của app", async () => {
    const { space, canvas } = await map();
    space.menu.mockResolvedValue("delete");
    await act(async () => void fireEvent.contextMenu(canvas, { clientX: 50, clientY: 50, button: 2 }));
    fireEvent.click(screen.getByRole("menuitem", { name: "Menu Windows đầy đủ…" }));
    await waitFor(() => expect(space.remove).toHaveBeenCalledExactlyOnceWith(1, 1));
  });
});

it("lệnh chạy lâu xong giữa lúc đang đổi tên không làm mất ô đổi tên", async () => {
  const { ipc, paste } = await open(["f0", "f1"]);
  let finish!: (s: OpSummary) => void;
  paste.mockImplementation(() => new Promise<OpSummary>((resolve) => (finish = resolve)));
  key("v", { ctrlKey: true });
  select("f0");
  key("F2");
  const box = screen.getByRole("textbox", { name: "Tên mới" });
  fireEvent.change(box, { target: { value: "đang gõ" } });
  await act(async () => finish(done({ message: "Đã chép 1 mục", names: ["f9"] })));
  expect((screen.getByRole("textbox", { name: "Tên mới" }) as HTMLInputElement).value).toBe("đang gõ");
  expect(ipc.opened).toBe(1);
  key("Escape", {}, screen.getByRole("textbox", { name: "Tên mới" }));
  await waitFor(() => expect(ipc.opened).toBe(2));
});
