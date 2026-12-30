import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { App } from "./App";
import type { SpaceEvent, SpaceOpened, SpaceRow, Tile, TileRequest } from "./ipc";
import { fakeIpc } from "./listing/fakeIpc";

/** Right-click and open the Windows context menu. */
const windowsMenu = (on: Element) => {
  fireEvent.contextMenu(on);
  fireEvent.click(screen.getByRole("menuitem", { name: "Menu Windows đầy đủ…" }));
};

// jsdom has no canvas: provide a no-op drawing context.
beforeEach(() => {
  const ctx = new Proxy({ measureText: () => ({ width: 0 }) } as Record<string, unknown>, {
    get: (target, key: string) => target[key] ?? (() => {}),
  });
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation((() => ctx) as never);
});
afterEach(() => vi.restoreAllMocks());

const tile = (id: number, x: number, over: Partial<Tile> = {}): Tile => ({
  id, kind: "file", x, y: 0, w: 100, h: 100, depth: 1, name: `f${id}`, ext: "mp4", size: 1024, files: 1, unreadable: false, ...over,
});
const TILES = [tile(1, 0, { kind: "folder", name: "phim", ext: "" }), tile(2, 100, { name: "a.mp4" })];
const spaceRow = (id: number): SpaceRow => ({
  id, name: id === 1 ? "phim" : "a.mp4", ext: id === 1 ? "" : "mp4", kind: id === 1 ? "folder" : "file",
  size: 5 * 1024 * 1024, files: id === 1 ? 1234 : 1, modifiedMs: 0, unreadable: false,
});

function setup() {
  const ipc = fakeIpc(["f0", "f1", "f2"]);
  const spies = {
    openDir: vi.spyOn(ipc, "openDir"),
    setView: vi.spyOn(ipc, "setView"),
    viewerFor: vi.spyOn(ipc, "viewerFor"),
    spaceOpen: vi.spyOn(ipc, "spaceOpen").mockImplementation(async (_path: string, _force: boolean, _on: (e: SpaceEvent) => void): Promise<SpaceOpened> => ({ session: 1, focus: 0, scannedMs: null, gap: false })),
    spaceTiles: vi.spyOn(ipc, "spaceTiles").mockImplementation(async (_s: number, _r: TileRequest) => ({ version: 1, focus: spaceRow(1), tiles: TILES })),
    spaceRow: vi.spyOn(ipc, "spaceRow").mockImplementation(async (_s: number, id: number) => spaceRow(id)),
    spacePath: vi.spyOn(ipc, "spacePath").mockImplementation(async () => "C:\\x\\a\\phim"),
    spaceMenu: vi.spyOn(ipc, "spaceMenu"),
    spaceOpenItem: vi.spyOn(ipc, "spaceOpenItem"),
    spaceStop: vi.spyOn(ipc, "spaceStop"),
    spaceClose: vi.spyOn(ipc, "spaceClose"),
  };
  render(<App ipc={ipc} initialPath="C:\x\a" />);
  return { ipc, ...spies };
}

const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });
const map = () => screen.queryByRole("application", { name: "Bản đồ dung lượng" });
const table = () => screen.queryByRole("grid");
const filterBox = () => screen.getByRole<HTMLInputElement>("searchbox");
const shown = () => screen.getByRole("navigation", { name: "Đường dẫn hiện tại" }).textContent;
const press = (key: string, init = {}) => act(async () => void fireEvent.keyDown(document.activeElement ?? document.body, { key, ...init }));
const settle = () => act(async () => new Promise((resolve) => setTimeout(resolve, 20)));
const toMap = async () => {
  fireEvent.click(button("Bản đồ"));
  await settle();
};
const toList = async () => {
  fireEvent.click(button("Danh sách"));
  await settle();
};
const click = (x: number) => act(async () => void fireEvent.click(map()!, { clientX: x, clientY: 50, detail: 1 }));

it("Danh sách không quét", async () => {
  const s = setup();
  await screen.findByText("f1");
  expect(button("Danh sách").getAttribute("aria-pressed")).toBe("true");
  expect(button("Bản đồ").getAttribute("aria-pressed")).toBe("false");
  // Enter subfolder, go to parent, filter, F5.
  fireEvent.click(button("Gõ đường dẫn"));
  fireEvent.change(screen.getByRole("textbox", { name: "Đường dẫn" }), { target: { value: "C:\\x\\a\\b" } });
  fireEvent.submit(screen.getByRole("textbox", { name: "Đường dẫn" }).closest("form")!);
  await settle();
  fireEvent.click(button("Lên thư mục cha"));
  await settle();
  fireEvent.change(filterBox(), { target: { value: "f1" } });
  await settle();
  await press("F5");
  await settle();
  expect(s.openDir.mock.calls.length).toBeGreaterThan(2);
  for (const command of [s.spaceOpen, s.spaceTiles, s.spaceRow, s.spacePath, s.spaceMenu, s.spaceOpenItem, s.spaceStop]) expect(command).not.toHaveBeenCalled();
  expect(map()).toBeNull();
});

it("bấm Bản đồ mới quét, về Danh sách thì đóng và đọc lại thư mục", async () => {
  const s = setup();
  await screen.findByText("f1");
  await toMap();
  expect(s.spaceOpen).toHaveBeenCalledTimes(1);
  expect(s.spaceOpen.mock.calls[0].slice(0, 2)).toEqual(["C:\\x\\a", false]);
  expect(button("Bản đồ").getAttribute("aria-pressed")).toBe("true");
  expect(table()).toBeNull();
  expect(document.querySelector("footer")!.textContent).not.toContain("mục");
  expect(s.spaceClose).not.toHaveBeenCalled();
  const opened = s.openDir.mock.calls.length;
  await toList();
  expect(s.spaceClose).toHaveBeenCalledTimes(1);
  expect(map()).toBeNull();
  // The Windows context menu on the space map may have deleted or renamed files.
  expect(s.openDir.mock.calls.length).toBe(opened + 1);
  await screen.findByText("f1");
});

it("con trỏ vào bản đồ sau khi bấm Bản đồ, nên Enter mở ô chứ không bấm nút", async () => {
  const s = setup();
  await screen.findByText("f1");
  button("Bản đồ").focus();
  await toMap();
  expect(document.activeElement).toBe(map());
  // Clicking the button again while in Space map does the same.
  button("Bản đồ").focus();
  await toMap();
  expect(document.activeElement).toBe(map());
  await press("ArrowRight");
  await press("Enter");
  await settle();
  expect(s.spacePath).toHaveBeenCalledTimes(1);
});

it("đi lại trong Bản đồ", async () => {
  const s = setup();
  await screen.findByText("f1");
  await toMap();
  await click(50);
  await act(async () => void fireEvent.doubleClick(map()!, { clientX: 50, clientY: 50 }));
  await settle();
  expect(shown()).toContain("phim");
  expect(s.spaceOpen.mock.lastCall!.slice(0, 2)).toEqual(["C:\\x\\a\\phim", false]);
  fireEvent.click(button("Quay lại"));
  await settle();
  expect(shown()).not.toContain("phim");
  expect(s.spaceOpen.mock.lastCall!.slice(0, 2)).toEqual(["C:\\x\\a", false]);
  expect(map()).toBeTruthy();
  expect(table()).toBeNull();
  expect(s.spaceClose).not.toHaveBeenCalled();
});

it("khung chi tiết hiện ô đang chọn, không xem trước; đổi thư mục hay kiểu xem thì bỏ", async () => {
  const s = setup();
  await screen.findByText("f1");
  fireEvent.click(screen.getByText("f1"));
  await screen.findByRole("heading", { name: "f1" });
  await toMap();
  const pane = () => screen.getByRole("complementary", { name: "Chi tiết" }).textContent;
  expect(screen.queryByRole("heading", { name: "f1" })).toBeNull();
  s.viewerFor.mockClear();

  await click(50);
  await settle();
  screen.getByRole("heading", { name: "phim" });
  expect(pane()).toContain("Thư mục · 5,0 MB");
  expect(pane()).toContain("1.234 file");
  expect(pane()).toContain("Sửa ");
  await click(150);
  await settle();
  screen.getByRole("heading", { name: "a.mp4" });
  expect(pane()).toContain("Video MP4 · 5,0 MB");
  expect(pane()).not.toContain("1 file");
  expect(s.viewerFor).not.toHaveBeenCalled();

  fireEvent.click(button("Lên thư mục cha"));
  expect(screen.queryByRole("heading", { name: "a.mp4" })).toBeNull();
  await settle();
  await click(50);
  await settle();
  screen.getByRole("heading", { name: "phim" });
  await toList();
  expect(screen.queryByRole("heading", { name: "phim" })).toBeNull();
});

it("F5 ở Bản đồ quét lại, không đọc lại danh sách", async () => {
  const s = setup();
  await screen.findByText("f1");
  await toMap();
  const opened = s.openDir.mock.calls.length;
  await press("F5");
  await settle();
  expect(s.spaceOpen.mock.lastCall!.slice(0, 2)).toEqual(["C:\\x\\a", true]);
  fireEvent.click(button("Đọc lại (F5)"));
  await settle();
  expect(s.spaceOpen).toHaveBeenCalledTimes(3);
  expect(s.spaceOpen.mock.lastCall![1]).toBe(true);
  expect(s.openDir.mock.calls.length).toBe(opened);
  // Re-entering Space map is not F5.
  await toList();
  await toMap();
  expect(s.spaceOpen.mock.lastCall![1]).toBe(false);
});

it("lọc riêng từng kiểu xem", async () => {
  const s = setup();
  await screen.findByText("f1");
  expect(filterBox().placeholder).toBe("Lọc theo tên (Ctrl F)");
  await toMap();
  expect(filterBox().placeholder).toBe("*.jpg;>1mb;<3months");
  fireEvent.change(filterBox(), { target: { value: "*.jpg" } });
  await settle();
  expect(s.spaceTiles.mock.lastCall![1].filter).toBe("*.jpg");
  expect(s.setView).not.toHaveBeenCalled();
  await toList();
  expect(filterBox().value).toBe("");
  await screen.findByText("f1");
  expect(s.setView).not.toHaveBeenCalled();
  // Each view keeps its own filter until leaving the folder.
  await toMap();
  expect(filterBox().value).toBe("*.jpg");
  fireEvent.click(button("Lên thư mục cha"));
  await settle();
  expect(filterBox().value).toBe("");
});

it("lỗi của Bản đồ hiện ở chân trang và hết khi đổi kiểu xem", async () => {
  const s = setup();
  await screen.findByText("f1");
  await toMap();
  s.spaceOpenItem.mockRejectedValue({ code: "io", message: "Không mở được." });
  await click(150);
  await act(async () => void fireEvent.doubleClick(map()!, { clientX: 150, clientY: 50 }));
  expect(screen.getByText("Không mở được.").closest("footer")).toBeTruthy();
  await toList();
  expect(screen.queryByText("Không mở được.")).toBeNull();
});

it("Backspace, Ctrl F chạy như ở Danh sách; nút Hiện file ẩn bị tắt", async () => {
  setup();
  await screen.findByText("f1");
  expect(button("Hiện file ẩn").disabled).toBe(false);
  await toMap();
  expect(button("Hiện file ẩn").disabled).toBe(true);
  await press("f", { ctrlKey: true });
  await waitFor(() => expect(filterBox().selectionStart).toBe(0));
  filterBox().focus();
  await press("Backspace");
  expect(shown()).toBe("C:›x›a›");
  map()!.focus();
  await press("Backspace");
  await settle();
  expect(shown()).toBe("C:›x›");
  await toList();
  expect(button("Hiện file ẩn").disabled).toBe(false);
});

it("menu của Danh sách trả lời muộn không đưa dòng đã chọn vào khung chi tiết của Bản đồ", async () => {
  const s = setup();
  let answer!: (outcome: never) => void;
  s.ipc.showContextMenu = () => new Promise<never>((resolve) => (answer = resolve));
  s.ipc.findIds = async () => [1];
  await screen.findByText("f1");
  windowsMenu(screen.getByText("f1"));
  await toMap();
  await act(async () => answer("invoked" as never));
  await settle();
  expect(screen.queryByRole("heading", { name: "f1" })).toBeNull();
  expect(screen.getByRole("complementary", { name: "Chi tiết" }).textContent).toBe("Chọn một ô để xem chi tiết");
});

const rowOf = (name: string) => screen.getByRole("row", { name: new RegExp(`^${name}`) });
const scroller = () => document.querySelector(".scroller")!;
const selectAndScroll = async (s: ReturnType<typeof setup>) => {
  s.ipc.findIds = async (_session, names) => (names.includes("f2") ? [2] : []);
  await screen.findByText("f2");
  fireEvent.click(rowOf("f2"));
  scroller().scrollTop = 500;
};

it("qua Bản đồ rồi về vẫn giữ mục đang chọn và vị trí cuộn; đã đổi thư mục thì không", async () => {
  const s = setup();
  await selectAndScroll(s);
  await toMap();
  await toList();
  await waitFor(() => expect(rowOf("f2").getAttribute("aria-selected")).toBe("true"));
  expect(scroller().scrollTop).toBe(500);
  screen.getByRole("heading", { name: "f2" });

  await toMap();
  fireEvent.click(button("Lên thư mục cha"));
  await settle();
  await toList();
  await screen.findByText("f2");
  expect(rowOf("f2").getAttribute("aria-selected")).toBe("false");
  expect(scroller().scrollTop).toBe(0);
});

it("sang Bản đồ khi Danh sách chưa đọc lại xong cũng không mất chỗ", async () => {
  const s = setup();
  await selectAndScroll(s);
  const openDir = s.ipc.openDir;
  let held: (() => void)[] | undefined;
  s.ipc.openDir = (path, view, onEvent) => openDir(path, view, (e) => (held ? void held.push(() => onEvent(e)) : onEvent(e)));
  await toMap();
  held = [];
  await toList();
  await toMap();
  const release: (() => void)[] = held;
  held = undefined;
  await act(async () => release.forEach((send) => send()));
  await settle();
  await toList();
  await waitFor(() => expect(rowOf("f2").getAttribute("aria-selected")).toBe("true"));
  expect(scroller().scrollTop).toBe(500);
});

it("đã đổi thư mục trên Bản đồ thì lần đọc lại dở dang của Danh sách không trả chỗ cũ nữa", async () => {
  const s = setup();
  await selectAndScroll(s);
  const openDir = s.ipc.openDir;
  let held: (() => void)[] | undefined;
  s.ipc.openDir = (path, view, onEvent) => openDir(path, view, (e) => (held ? void held.push(() => onEvent(e)) : onEvent(e)));
  await toMap();
  held = [];
  await toList();
  await toMap();
  const release: (() => void)[] = held;
  held = undefined;
  await act(async () => release.forEach((send) => send()));
  fireEvent.click(button("Lên thư mục cha"));
  await settle();
  fireEvent.click(button("Quay lại"));
  await settle();
  await toList();
  await waitFor(() => rowOf("f2"));
  expect(rowOf("f2").getAttribute("aria-selected")).toBe("false");
  expect(scroller().scrollTop).toBe(0);
});

it("lệnh trong menu của Danh sách xong khi đã ở Bản đồ thì về vẫn đúng vị trí cuộn", async () => {
  const s = setup();
  let answer!: (outcome: never) => void;
  s.ipc.showContextMenu = () => new Promise<never>((resolve) => (answer = resolve));
  await selectAndScroll(s);
  windowsMenu(rowOf("f2"));
  await toMap();
  await act(async () => answer("invoked" as never));
  await settle();
  await toList();
  await waitFor(() => expect(rowOf("f2").getAttribute("aria-selected")).toBe("true"));
  expect(scroller().scrollTop).toBe(500);
});

it("đang lọc Bản đồ thì khung chi tiết nói rõ số của thư mục là tổng, không lọc", async () => {
  setup();
  await screen.findByText("f1");
  await toMap();
  const pane = () => screen.getByRole("complementary", { name: "Chi tiết" }).textContent;
  await click(50);
  await settle();
  expect(pane()).not.toContain("không lọc");
  fireEvent.change(filterBox(), { target: { value: "*.mp4" } });
  await settle();
  expect(pane()).toContain("5,0 MB");
  expect(pane()).toContain("Tổng, không lọc");
  // A file's size does not change with the filter.
  await click(150);
  await settle();
  screen.getByRole("heading", { name: "a.mp4" });
  expect(pane()).not.toContain("không lọc");
  await click(50);
  await settle();
  fireEvent.change(filterBox(), { target: { value: " " } });
  await settle();
  expect(pane()).not.toContain("không lọc");
});

it("Alt+Trái, Alt+Phải khi không còn lịch sử thì không bỏ chọn, không xóa bộ lọc", async () => {
  setup();
  await screen.findByText("f1");
  await toMap();
  await click(150);
  await settle();
  fireEvent.change(filterBox(), { target: { value: "*.mp4" } });
  await press("ArrowLeft", { altKey: true });
  await press("ArrowRight", { altKey: true });
  screen.getByRole("heading", { name: "a.mp4" });
  expect(filterBox().value).toBe("*.mp4");
});

it("Bản đồ chưa chọn ô nào thì khung chi tiết mời chọn ô", async () => {
  setup();
  await screen.findByText("f1");
  const pane = () => screen.getByRole("complementary", { name: "Chi tiết" }).textContent;
  expect(pane()).toBe("Chọn một file để xem");
  await toMap();
  expect(pane()).toBe("Chọn một ô để xem chi tiết");
});

it("quét xong mà có chỗ phình ra thì hiện nút, bấm một dòng để tới đó", async () => {
  const ipc = fakeIpc(["a.txt"]);
  ipc.spaceOpen = vi.fn(async (_path: string, _force: boolean, onEvent: (e: SpaceEvent) => void) => {
    queueMicrotask(() => onEvent({ type: "done", version: 1, files: 1, bytes: 1, unreadable: 0 }));
    return { session: 7, focus: 0, scannedMs: null, gap: false };
  });
  ipc.spaceGrowth = vi.fn(async () => ({ sinceMs: 0, items: [{ path: "C:\\x\\tải về", size: 900 * 1024 * 1024, before: 100 * 1024 * 1024 }] }));
  render(<App ipc={ipc} initialPath="C:\x" />);
  await screen.findByText("a.txt");
  fireEvent.click(screen.getByRole("button", { name: "Bản đồ" }));
  fireEvent.click(await screen.findByRole("button", { name: "1 chỗ phình ra" }));
  expect(screen.getByText("+800 MB")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "C:\\x\\tải về" }));
  await waitFor(() => expect(ipc.spaceOpen).toHaveBeenCalledWith("C:\\x\\tải về", false, expect.any(Function)));
  expect(ipc.spaceGrowth).toHaveBeenCalledWith(7);
});

it("bấm một loại file thì bản đồ chỉ còn loại đó", async () => {
  const ipc = fakeIpc(["a.txt"]);
  ipc.spaceOpen = vi.fn(async (_path: string, _force: boolean, onEvent: (e: SpaceEvent) => void) => {
    queueMicrotask(() => onEvent({ type: "done", version: 1, files: 1, bytes: 1, unreadable: 0 }));
    return { session: 7, focus: 3, scannedMs: null, gap: false };
  });
  ipc.spaceTypes = vi.fn(async () => [{ ext: "csv", size: 3 * 1024 * 1024, files: 2 }]);
  render(<App ipc={ipc} initialPath="C:\x" />);
  await screen.findByText("a.txt");
  fireEvent.click(screen.getByRole("button", { name: "Bản đồ" }));
  fireEvent.click(await screen.findByRole("button", { name: "Theo loại file" }));
  fireEvent.click(await screen.findByRole("button", { name: "Bảng tính" }));
  expect(ipc.spaceTypes).toHaveBeenCalledWith(7, 3);
  expect(filterBox().value).toBe("*.xls;*.xlsx;*.ods;*.csv");
  expect(screen.queryByRole("dialog")).toBeNull();
});
