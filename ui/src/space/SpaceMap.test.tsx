import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { SpaceEvent, SpaceOpened, SpaceRow, Tile, TileMap, TileRequest } from "../ipc";
import { fakeIpc } from "../listing/fakeIpc";
import { SpaceMap, type SpaceMapProps } from "./SpaceMap";

const tile = (id: number, x: number, over: Partial<Tile> = {}): Tile => ({
  id, kind: "file", x, y: 0, w: 100, h: 100, depth: 1, name: `f${id}.txt`, ext: "txt", size: 1024, files: 1, unreadable: false, ...over,
});
const TILES = [
  tile(1, 0, { kind: "folder", name: "phim", ext: "" }),
  tile(2, 100, { name: "a.mp4", ext: "mp4" }),
  tile(0, 200, { kind: "rest", name: "7 mục nhỏ", ext: "", files: 7 }),
  tile(0, 300, { kind: "free", name: "Còn trống", ext: "" }),
];
const row = (id: number, over: Partial<SpaceRow> = {}): SpaceRow => ({
  id, name: `r${id}`, ext: "", kind: "folder", size: 4096, files: 1234, modifiedMs: 0, unreadable: false, ...over,
});
const mapOf = (version: number, tiles = TILES, focus = row(0)): TileMap => ({ version, focus, tiles });

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((yes, no) => ([resolve, reject] = [yes, no]));
  return { promise, resolve, reject };
}

/** Mock canvas context: records every fill, stroke, and text draw along with its color. */
let drawn: { op: string; style: string; args: unknown[] }[];
const context = () => {
  const ctx: Record<string, unknown> = { measureText: (s: string) => ({ width: s.length * 6 }) };
  const log = (op: string, style: string) => (...args: unknown[]) => void drawn.push({ op, style: String(ctx[style]), args });
  ctx.fillRect = log("fill", "fillStyle");
  ctx.fillText = log("text", "fillStyle");
  ctx.strokeRect = log("box", "strokeStyle");
  ctx.stroke = log("stroke", "strokeStyle");
  for (const name of ["setTransform", "clearRect", "save", "restore", "beginPath", "rect", "clip", "moveTo", "lineTo"]) ctx[name] = () => {};
  return ctx;
};
const texts = () => drawn.filter((d) => d.op === "text").map((d) => d.args[0]);
const boxes = (style: string) => drawn.filter((d) => d.op === "box" && d.style === style);

let version: number;
let emits: ((e: SpaceEvent) => void)[];
beforeEach(() => {
  vi.useFakeTimers();
  drawn = [];
  emits = [];
  version = 1;
  const ctx = context();
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation((() => ctx) as never);
  for (const token of ["surface", "ink", "acc", "vid", "folder", "line", "mute"]) document.documentElement.style.setProperty(`--${token}`, token);
});
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const flush = (ms = 0) => act(() => vi.advanceTimersByTimeAsync(ms));
const emit = (e: SpaceEvent, at = emits.length - 1) => act(async () => emits[at](e));
const progress = (v: number): SpaceEvent => ({ type: "progress", version: v, files: 1200, bytes: 2048 });
const done = (v: number, unreadable = 0): SpaceEvent => ({ type: "done", version: v, files: 1200, bytes: 2048, unreadable });

function setup(over: Partial<SpaceMapProps> = {}, opened: Partial<SpaceOpened> = {}) {
  const ipc = Object.assign(fakeIpc([]), {
    spaceOpen: vi.fn(async (_path: string, _force: boolean, onEvent: (e: SpaceEvent) => void): Promise<SpaceOpened> => {
      emits.push(onEvent);
      return { session: emits.length, focus: 0, scannedMs: null, gap: false, ...opened };
    }),
    spaceTiles: vi.fn(async (_session: number, _request: TileRequest) => mapOf(version)),
    spaceRow: vi.fn(async (_session: number, id: number) => row(id)),
    spacePath: vi.fn(async (_session: number, id: number) => `D:\\x\\${id}`),
    spaceMenu: vi.fn(async (_session: number, _id: number): Promise<"invoked" | "cancelled"> => "cancelled"),
    spaceOpenItem: vi.fn(async (_session: number, _id: number) => {}),
    spaceStop: vi.fn(async (_session: number) => {}),
    spaceClose: vi.fn(async () => {}),
  });
  const calls = { onGo: vi.fn(), onSelect: vi.fn(), onProblem: vi.fn() };
  const props: SpaceMapProps = { ipc, path: "D:\\x", filter: "", reload: 0, ...calls, ...over };
  const view = render(<SpaceMap {...props} />);
  const change = async (next: Partial<SpaceMapProps>) => {
    view.rerender(<SpaceMap {...Object.assign(props, next)} />);
    await flush();
  };
  return { ipc, ...calls, change, unmount: view.unmount };
}
const canvas = () => screen.getByLabelText("Bản đồ dung lượng");
const click = (x: number) => act(async () => void fireEvent.click(canvas(), { clientX: x, clientY: 50, detail: 1 }));
const doubleClick = async (x: number) => {
  await click(x);
  await act(async () => {
    fireEvent.click(canvas(), { clientX: x, clientY: 50, detail: 2 });
    fireEvent.doubleClick(canvas(), { clientX: x, clientY: 50, detail: 2 });
  });
};
const rightClick = (x: number) => act(async () => void fireEvent.contextMenu(canvas(), { clientX: x, clientY: 50, button: 2 }));
/** Menu key or Shift+F10: Edge fires `contextmenu` with `button` set to -1. */
const menuKey = () => act(async () => void fireEvent.contextMenu(canvas(), { button: -1 }));
/** Pick the Windows menu item from the currently open menu. */
const full = () => act(async () => void fireEvent.click(screen.getByRole("menuitem", { name: "Menu Windows đầy đủ…" })));
const press = (key: string, init = {}) => act(async () => void fireEvent.keyDown(canvas(), { key, ...init }));

it("mở một lần, đóng một lần khi tháo ra", async () => {
  const { ipc, unmount } = setup();
  await flush();
  expect(ipc.spaceOpen).toHaveBeenCalledTimes(1);
  expect(ipc.spaceOpen.mock.calls[0].slice(0, 2)).toEqual(["D:\\x", false]);
  expect(ipc.spaceTiles).toHaveBeenCalledWith(1, { focus: 0, width: 1000, height: 740, depth: 3, filter: "" });
  expect(ipc.spaceClose).not.toHaveBeenCalled();
  unmount();
  expect(ipc.spaceClose).toHaveBeenCalledTimes(1);
});

it("đổi thư mục, lọc, F5 không đóng bản đồ; chỉ F5 mới quét lại từ đầu", async () => {
  const { ipc, change } = setup({ reload: 4 });
  await flush();
  await change({ path: "D:\\x\\1" });
  await change({ filter: "*.mp4" });
  await change({ reload: 5 });
  await change({ path: "D:\\y" });
  expect(ipc.spaceOpen.mock.calls.map((c) => c.slice(0, 2))).toEqual([["D:\\x", false], ["D:\\x\\1", false], ["D:\\x\\1", true], ["D:\\y", false]]);
  expect(ipc.spaceClose).not.toHaveBeenCalled();
});

it("bấm để chọn, bấm đúp thư mục để vào, bấm đúp file để mở", async () => {
  const { ipc, onGo, onSelect } = setup();
  await flush();
  await click(50);
  expect(ipc.spaceRow).toHaveBeenCalledWith(1, 1);
  expect(onSelect).toHaveBeenLastCalledWith(row(1), 1);
  expect(document.querySelector("[aria-live=polite]")!.textContent).toBe("phim, 1,0 KB");
  expect(boxes("acc")).toHaveLength(1);
  await doubleClick(50);
  expect(onGo).toHaveBeenCalledExactlyOnceWith("D:\\x\\1");
  await doubleClick(150);
  expect(ipc.spaceOpenItem).toHaveBeenCalledExactlyOnceWith(1, 2);
  expect(onGo).toHaveBeenCalledTimes(1);
});

it("bản đồ xê dịch giữa hai cú bấm thì vẫn mở đúng ô đã bấm", async () => {
  const { ipc } = setup();
  await flush();
  await click(150);
  ipc.spaceTiles.mockResolvedValue(mapOf(2, [tile(3, 100, { name: "khác.exe" }), tile(2, 200)]));
  await emit(progress(2));
  await flush(50);
  await act(async () => void fireEvent.click(canvas(), { clientX: 150, clientY: 50, detail: 2 }));
  await act(async () => void fireEvent.doubleClick(canvas(), { clientX: 150, clientY: 50, detail: 2 }));
  expect(ipc.spaceOpenItem).toHaveBeenCalledExactlyOnceWith(1, 2);
});

it("chuột phải chọn ô rồi mở menu Windows; phím Menu dùng ô đang chọn", async () => {
  const { ipc, onSelect } = setup();
  await flush();
  await rightClick(150);
  await full();
  expect(onSelect).toHaveBeenLastCalledWith(row(2), 1);
  expect(ipc.spaceMenu).toHaveBeenCalledExactlyOnceWith(1, 2);
  await click(50);
  await menuKey();
  await full();
  expect(ipc.spaceMenu).toHaveBeenLastCalledWith(1, 1);
  await press("Escape");
  await menuKey();
  expect(screen.queryByRole("menu")).toBeNull();
  expect(ipc.spaceMenu).toHaveBeenCalledTimes(2);
});

it.each([["rest", 250, "7 mục nhỏ, 1,0 KB"], ["free", 350, "Còn trống, 1,0 KB"]])("ô %s không mở, không có menu", async (_kind, x, label) => {
  const { ipc, onGo, onSelect } = setup();
  await flush();
  await doubleClick(x);
  await rightClick(x);
  expect(document.querySelector("[aria-live=polite]")!.textContent).toBe(label);
  await menuKey();
  await press("Enter");
  await press("ContextMenu");
  await press("F10", { shiftKey: true });
  expect(screen.queryByRole("menu")).toBeNull();
  expect(ipc.spaceMenu).not.toHaveBeenCalled();
  expect(ipc.spaceOpenItem).not.toHaveBeenCalled();
  expect(ipc.spacePath).not.toHaveBeenCalled();
  expect(ipc.spaceRow).not.toHaveBeenCalled();
  expect(onGo).not.toHaveBeenCalled();
  expect(onSelect.mock.calls.every(([r]) => r === undefined)).toBe(true);
});

it("bàn phím: mũi tên chọn ô, Enter mở, Esc bỏ chọn", async () => {
  const { ipc, onGo, onSelect } = setup();
  await flush();
  await press("ArrowRight");
  expect(onSelect).toHaveBeenLastCalledWith(row(1), 1);
  await press("Enter");
  expect(onGo).toHaveBeenCalledExactlyOnceWith("D:\\x\\1");
  await press("ArrowRight");
  await press("Enter");
  expect(ipc.spaceOpenItem).toHaveBeenCalledExactlyOnceWith(1, 2);
  // Holding Enter must not open files repeatedly.
  await press("Enter", { repeat: true });
  expect(ipc.spaceOpenItem).toHaveBeenCalledTimes(1);
  await press("Escape");
  expect(onSelect).toHaveBeenLastCalledWith(undefined);
  expect(document.querySelector("[aria-live=polite]")!.textContent).toBe("");
});

it("số cấp đổi bằng nút và phím + -, trong khoảng 1 đến 8", async () => {
  const { ipc } = setup();
  await flush();
  const depth = () => ipc.spaceTiles.mock.lastCall![1].depth;
  fireEvent.click(screen.getByRole("button", { name: "Thêm cấp" }));
  await flush(50);
  expect(depth()).toBe(4);
  for (let i = 0; i < 9; i++) await press("+");
  await flush(50);
  expect(depth()).toBe(8);
  expect(screen.getByRole<HTMLButtonElement>("button", { name: "Thêm cấp" }).disabled).toBe(true);
  for (let i = 0; i < 9; i++) await press("-");
  await flush(50);
  expect(depth()).toBe(1);
  expect(screen.getByRole<HTMLButtonElement>("button", { name: "Bớt cấp" }).disabled).toBe(true);
});

it("rê chuột hiện tên và dung lượng", async () => {
  setup();
  await flush();
  fireEvent.mouseMove(canvas(), { clientX: 150, clientY: 50 });
  expect(screen.getByRole("tooltip").textContent).toBe("a.mp4, 1,0 KB");
  fireEvent.mouseLeave(canvas());
  expect(screen.queryByRole("tooltip")).toBeNull();
});

it("chỉ một lần hỏi ô đang chờ; 10 sự kiện dồn thành một lần hỏi, sau khi nghỉ bằng thời gian vừa tốn", async () => {
  const { ipc } = setup();
  const first = deferred<TileMap>();
  ipc.spaceTiles.mockReturnValueOnce(first.promise);
  await flush();
  for (let v = 2; v <= 11; v++) await emit(progress(v));
  await flush(300);
  expect(ipc.spaceTiles).toHaveBeenCalledTimes(1);
  version = 11;
  await act(async () => first.resolve(mapOf(1)));
  await flush(299);
  expect(ipc.spaceTiles).toHaveBeenCalledTimes(1);
  await flush(1);
  expect(ipc.spaceTiles).toHaveBeenCalledTimes(2);
  await flush(1000);
  expect(ipc.spaceTiles).toHaveBeenCalledTimes(2);
});

it("đổi thư mục khi đang chờ: sự kiện và câu trả lời cũ không vẽ, không chọn, và vẫn chỉ một lần hỏi", async () => {
  const { ipc, onSelect, onGo, onProblem, change } = setup();
  await flush();
  const [oldRow, oldPath, oldTiles] = [deferred<SpaceRow>(), deferred<string>(), deferred<TileMap>()];
  ipc.spaceRow.mockReturnValueOnce(oldRow.promise);
  ipc.spacePath.mockReturnValueOnce(oldPath.promise);
  await doubleClick(50);
  ipc.spaceTiles.mockReturnValueOnce(oldTiles.promise);
  await emit(progress(2));
  await flush(50);
  expect(ipc.spaceTiles).toHaveBeenCalledTimes(2);

  await change({ path: "D:\\y" });
  drawn = [];
  onSelect.mockClear();
  await emit({ type: "progress", version: 99, files: 99, bytes: 99 * 1024 }, 0);
  await emit({ type: "failed", error: { code: "notFound", message: "cũ" } }, 0);
  expect(ipc.spaceTiles).toHaveBeenCalledTimes(2);
  expect(screen.queryByText(/99/)).toBeNull();
  await act(async () => {
    oldRow.resolve(row(1));
    oldPath.resolve("D:\\x\\1");
    oldTiles.resolve(mapOf(2, [tile(9, 0, { name: "cũ.txt" })]));
  });
  expect(texts()).toEqual([]);
  await flush(50);
  expect(ipc.spaceTiles).toHaveBeenLastCalledWith(2, expect.anything());
  expect(texts()).toContain("a.mp4");
  expect(texts()).not.toContain("cũ.txt");
  expect(onSelect).not.toHaveBeenCalled();
  expect(onGo).not.toHaveBeenCalled();
  expect(onProblem).not.toHaveBeenCalledWith("cũ");
});

it("câu trả lời của bộ lọc cũ không được vẽ", async () => {
  const { ipc, change } = setup();
  await flush();
  const old = deferred<TileMap>();
  ipc.spaceTiles.mockReturnValueOnce(old.promise);
  await change({ filter: "a" });
  await flush(50);
  await change({ filter: "ab" });
  drawn = [];
  await act(async () => old.resolve(mapOf(1, [tile(9, 0, { name: "cũ.txt" })])));
  await flush(50);
  expect(texts()).not.toContain("cũ.txt");
  expect(ipc.spaceTiles.mock.lastCall![1].filter).toBe("ab");
});

it("mở bị lệnh sau vượt mặt thì lỗi của nó bị bỏ qua", async () => {
  const { ipc, onProblem, change } = setup();
  await flush();
  const old = deferred<SpaceOpened>();
  ipc.spaceOpen.mockReturnValueOnce(old.promise);
  await change({ path: "D:\\y" });
  await change({ path: "D:\\z" });
  await act(async () => old.reject({ code: "notFound", message: "Bản đồ này đã đóng." }));
  expect(screen.queryByText("Bản đồ này đã đóng.")).toBeNull();
  expect(onProblem).not.toHaveBeenCalled();
});

it("lọc sai: báo lỗi một lần, giữ bản đồ đang hiện và vẫn cập nhật nó", async () => {
  const { ipc, onProblem, change } = setup();
  await flush();
  ipc.spaceTiles.mockImplementation(async (_s, r) => {
    if (r.filter === ">abc") throw { code: "invalid", message: "Không hiểu “>abc”." };
    return mapOf(version);
  });
  await change({ filter: ">abc" });
  await flush(50);
  expect(onProblem).toHaveBeenCalledExactlyOnceWith("Không hiểu “>abc”.");
  fireEvent.mouseMove(canvas(), { clientX: 150, clientY: 50 });
  expect(screen.getByRole("tooltip").textContent).toContain("a.mp4");
  version = 2;
  await emit(progress(2));
  await flush(50);
  expect(ipc.spaceTiles.mock.lastCall![1].filter).toBe("");
  expect(onProblem).toHaveBeenCalledTimes(1);
  // Typing again clears the previous error, even when returning to the active filter.
  await change({ filter: "" });
  expect(onProblem).toHaveBeenLastCalledWith("");
});

it("dòng trạng thái theo từng sự kiện, và nút Dừng", async () => {
  const { ipc } = setup();
  await flush();
  await emit(progress(1));
  screen.getByText("Đang quét… 2,0 KB, 1.200 file");
  fireEvent.click(screen.getByRole("button", { name: "Dừng" }));
  expect(ipc.spaceStop).toHaveBeenCalledExactlyOnceWith(1);
  await emit({ type: "stopped", version: 1, files: 1200, bytes: 2048, unreadable: 2 });
  screen.getByText("Đã dừng ở 2,0 KB, 2 thư mục không đọc được");
  expect(screen.queryByRole("button", { name: "Dừng" })).toBeNull();
  await emit({ type: "changed", version: 1, files: 1199, bytes: 1024, unreadable: 0, ids: [1] });
  screen.getByText("Đã dừng ở 1,0 KB");
});

it("quét xong: số của thư mục đang xem, thư mục không đọc được, và lúc đã cũ", async () => {
  setup();
  await flush();
  await emit(done(1, 2));
  screen.getByText("4,0 KB, 1.234 file, 2 thư mục không đọc được");
  await emit({ type: "changed", version: 1, files: 1, bytes: 1, unreadable: 3, ids: [1] });
  screen.getByText("4,0 KB, 1.234 file, 3 thư mục không đọc được");
  await emit({ type: "stale" });
  screen.getByText("Có thể đã cũ, F5 để quét lại");
});

it("gap: ghi giờ quét và F5 để quét lại", async () => {
  setup({}, { gap: true, scannedMs: new Date(2026, 11, 25, 10, 32).getTime() });
  await flush();
  await emit(done(1));
  screen.getByText("Quét lúc 10:32, F5 để quét lại");
  await emit({ type: "stale" });
  screen.getByText("Quét lúc 10:32. Có thể đã cũ, F5 để quét lại");
});

it("quét lỗi: hiện lỗi, bỏ bản đồ cũ, Thử lại quét từ đầu", async () => {
  const { ipc } = setup();
  await flush();
  await emit({ type: "failed", error: { code: "notFound", message: "Không tìm thấy thư mục hoặc file." } });
  screen.getByText("Không tìm thấy thư mục hoặc file.");
  await press("ArrowRight");
  expect(ipc.spaceRow).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Thử lại" }));
  await flush();
  expect(ipc.spaceOpen.mock.lastCall!.slice(0, 2)).toEqual(["D:\\x", true]);
  expect(screen.queryByText("Không tìm thấy thư mục hoặc file.")).toBeNull();
});

it("thư mục đang xem bị xóa khi cây còn: báo lỗi, không hỏi lại liên tục", async () => {
  const { ipc } = setup();
  await flush();
  ipc.spaceTiles.mockRejectedValue({ code: "notFound", message: "Không tìm thấy thư mục hoặc file." });
  await emit({ type: "changed", version: 2, files: 1, bytes: 1, unreadable: 0, ids: [0] });
  await flush(50);
  screen.getByText("Không tìm thấy thư mục hoặc file.");
  await flush(1000);
  expect(ipc.spaceTiles).toHaveBeenCalledTimes(2);
});

it("bản đồ rỗng: chỉ báo khi đã quét xong", async () => {
  const { ipc, change } = setup();
  ipc.spaceTiles.mockImplementation(async () => mapOf(version, [], row(0, { size: 0, files: 0 })));
  await flush();
  expect(screen.queryByText("Thư mục này không chiếm dung lượng")).toBeNull();
  await emit(done(1));
  screen.getByText("Thư mục này không chiếm dung lượng");
  await change({ filter: "*.zzz" });
  await flush(50);
  screen.getByText("Không có file nào khớp “*.zzz”");
});

it("ô đang chọn biến mất khỏi bản đồ thì bỏ chọn; đổi cỡ thì đọc lại chi tiết", async () => {
  const { ipc, onSelect } = setup();
  await flush();
  await click(150);
  ipc.spaceTiles.mockResolvedValueOnce(mapOf(2, [tile(2, 0, { size: 5000 })]));
  await emit(progress(2));
  await flush(50);
  expect(ipc.spaceRow).toHaveBeenCalledTimes(2);
  ipc.spaceTiles.mockResolvedValueOnce(mapOf(3, [tile(5, 0)]));
  await emit(progress(3));
  await flush(50);
  expect(onSelect).toHaveBeenLastCalledWith(undefined);
});

it("changed làm nháy ô đổi cỡ trong 600 ms, trừ khi Windows tắt hiệu ứng", async () => {
  const { ipc } = setup();
  await flush();
  await emit(done(1));
  const next = async (v: number) => {
    drawn = [];
    ipc.spaceTiles.mockResolvedValueOnce(mapOf(v, [TILES[0], { ...TILES[1], size: v * 5000 }]));
    await emit({ type: "changed", version: v, files: 1, bytes: 1, unreadable: 0, ids: [0] });
    await flush(50);
  };
  await next(2);
  expect(boxes("acc")).toHaveLength(1);
  drawn = [];
  await flush(600);
  expect(texts()).toContain("a.mp4");
  expect(boxes("acc")).toHaveLength(0);
  vi.spyOn(window, "matchMedia").mockReturnValue({ matches: true } as MediaQueryList);
  await next(3);
  expect(boxes("acc")).toHaveLength(0);
});

it("vẽ bằng màu của theme, bỏ ô không có kích thước, cắt tên dài, ô hẹp không ghi chữ", async () => {
  const { ipc, change } = setup();
  ipc.spaceTiles.mockResolvedValue(mapOf(1, [
    tile(1, 0, { name: "một cái tên rất là dài.mp4", ext: "mp4" }),
    tile(2, 100, { w: 39, name: "hẹp" }),
    tile(0, 140, { kind: "rest", w: 0, name: "0 mục" }),
    tile(3, 200, { kind: "folder", name: "kín", unreadable: true }),
  ]));
  await flush();
  const fills = drawn.filter((d) => d.op === "fill");
  expect(fills.some((d) => d.style === "vid" && d.args[0] === 0)).toBe(true);
  expect(fills.some((d) => d.args[2] === 0)).toBe(false);
  expect(texts().some((t) => /^một.*…$/.test(String(t)))).toBe(true);
  expect(texts()).not.toContain("hẹp");
  expect(drawn.some((d) => d.op === "stroke")).toBe(true);
  drawn = [];
  document.documentElement.style.setProperty("--vid", "tím");
  await change({ theme: { id: "t", name: "t", appearance: "dark", tokens: {} } });
  expect(drawn.some((d) => d.op === "fill" && d.style === "tím")).toBe(true);
});

it("lỗi khi mở file hay menu được báo ra", async () => {
  const { ipc, onProblem } = setup();
  await flush();
  ipc.spaceOpenItem.mockRejectedValue({ code: "unsupported", message: "Tên này dễ nhầm." });
  await doubleClick(150);
  expect(onProblem).toHaveBeenLastCalledWith("Tên này dễ nhầm.");
  ipc.spaceMenu.mockRejectedValue({ code: "notFound", message: "Không tìm thấy mục này." });
  await rightClick(150);
  await full();
  expect(onProblem).toHaveBeenLastCalledWith("Không tìm thấy mục này.");
});

it("lọc khớp toàn file 0 byte thì báo không chiếm dung lượng, không báo là không khớp", async () => {
  const { ipc, change } = setup();
  await flush();
  await emit(done(1));
  ipc.spaceTiles.mockImplementation(async () => mapOf(version, [], row(0, { size: 0, files: 40 })));
  await change({ filter: "*.txt" });
  await flush(50);
  screen.getByText("Thư mục này không chiếm dung lượng");
  expect(screen.queryByText(/Không có file nào khớp/)).toBeNull();
});

it("mở file hay menu không xóa mất lỗi của bộ lọc còn sai trong ô", async () => {
  const { ipc, onProblem, change } = setup();
  await flush();
  ipc.spaceTiles.mockImplementation(async (_s, r) => {
    if (r.filter === ">abc") throw { code: "invalid", message: "Không hiểu “>abc”." };
    return mapOf(version);
  });
  await change({ filter: ">abc" });
  await flush(50);
  await doubleClick(150);
  expect(ipc.spaceOpenItem).toHaveBeenCalledTimes(1);
  expect(onProblem).toHaveBeenLastCalledWith("Không hiểu “>abc”.");
  await rightClick(150);
  await full();
  expect(ipc.spaceMenu).toHaveBeenCalledTimes(1);
  expect(onProblem).toHaveBeenLastCalledWith("Không hiểu “>abc”.");
  // Once the filter is edited, the old error does not come back.
  await change({ filter: "" });
  await doubleClick(150);
  expect(onProblem).toHaveBeenLastCalledWith("");
});

it("câu trả lời có trước `changed` không làm mất cái nháy", async () => {
  const { ipc } = setup();
  await flush();
  await emit(done(1));
  const before = deferred<TileMap>();
  ipc.spaceTiles.mockReturnValueOnce(before.promise);
  fireEvent.click(screen.getByRole("button", { name: "Thêm cấp" }));
  await flush(50);
  ipc.spaceTiles.mockResolvedValue(mapOf(2, [TILES[0], { ...TILES[1], size: 5000 }]));
  await emit({ type: "changed", version: 2, files: 1, bytes: 1, unreadable: 0, ids: [0] });
  drawn = [];
  await act(async () => before.resolve(mapOf(1)));
  expect(boxes("acc")).toHaveLength(0);
  await flush(50);
  expect(boxes("acc")).toHaveLength(1);
});

it("lấy con trỏ vào canvas khi gắn vào và mỗi lần được yêu cầu", async () => {
  const { change } = setup({ focus: 1 });
  await flush();
  expect(document.activeElement).toBe(canvas());
  canvas().blur();
  await change({ focus: 2 });
  expect(document.activeElement).toBe(canvas());
});

it("Ctrl A trên bản đồ không bôi đen cả trang; trong ô nhập thì vẫn chọn chữ", async () => {
  setup();
  await flush();
  const input = document.body.appendChild(document.createElement("input"));
  expect(fireEvent.keyDown(canvas(), { key: "a", ctrlKey: true })).toBe(false);
  expect(fireEvent.keyDown(document.body, { key: "A", ctrlKey: true })).toBe(false);
  expect(fireEvent.keyDown(input, { key: "a", ctrlKey: true })).toBe(true);
  input.remove();
});
