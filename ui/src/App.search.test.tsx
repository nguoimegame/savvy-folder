import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

/** Right-click and open the Windows context menu. */
const windowsMenu = (on: Element) => {
  fireEvent.contextMenu(on);
  fireEvent.click(screen.getByRole("menuitem", { name: "Menu Windows đầy đủ…" }));
};

afterEach(() => vi.restoreAllMocks());

const X = "C:\\x";
const names = ["ke hoach", "ke khai", "khac"];

function start(opts: Parameters<typeof fakeIpc>[1] = {}, files = names) {
  const ipc = fakeIpc(files, opts);
  const opened: string[] = [];
  const openDir = ipc.openDir;
  ipc.openDir = (p, v, on) => (opened.push(p), openDir(p, v, on));
  const closed: number[] = [];
  ipc.closeDir = async (session) => void closed.push(session);
  render(<App ipc={ipc} initialPath={X} />);
  return { ipc, opened, closed };
}
const key = (k: string, more: object = {}, at: Element = document.body) => fireEvent.keyDown(at, { key: k, ...more });
const box = () => screen.getByRole<HTMLInputElement>("searchbox", { name: /^Tìm trong/ });
const noBox = () => expect(screen.queryByRole("searchbox", { name: /^Tìm trong/ })).toBeNull();
const button = (name: string | RegExp) => screen.getByRole<HTMLButtonElement>("button", { name });
const rowOf = (name: string) => screen.getByRole("row", { name: new RegExp(`^${name}`) });
const picked = () => screen.queryAllByRole("row").filter((r) => r.getAttribute("aria-selected") === "true").map((r) => r.querySelector(".name")!.textContent);
const scroller = () => document.querySelector(".scroller")!;

/** Open search and type a query. */
async function search(query: string) {
  await screen.findByText("khac");
  key("k", { ctrlKey: true });
  fireEvent.change(box(), { target: { value: query } });
  if (query) await waitFor(() => expect(screen.queryByText("khac")).toBeNull());
}
async function found(opts?: Parameters<typeof fakeIpc>[1]) {
  const app = start(opts);
  await search("ke");
  await screen.findByText("ke hoach");
  return app;
}

it("Danh sách không tìm", async () => {
  const { ipc } = start();
  await screen.findByText("khac");
  fireEvent.click(button("Lên thư mục cha"));
  fireEvent.click(button("Quay lại"));
  fireEvent.change(screen.getByRole("searchbox", { name: "Lọc theo tên" }), { target: { value: "ke" } });
  key("F5");
  await act(async () => {});
  expect(ipc.searches).toHaveLength(0);
});

it("Ctrl K mở tìm kiếm trong thư mục đang mở", async () => {
  const { ipc } = start();
  await screen.findByText("khac");
  expect(key("k", { ctrlKey: true })).toBe(false);
  await waitFor(() => expect(ipc.searches).toEqual([{ path: X, force: false, query: "" }]));
  expect(box().getAttribute("aria-label")).toBe("Tìm trong x");
  expect(document.activeElement).toBe(box());
  expect(screen.queryByRole("searchbox", { name: "Lọc theo tên" })).toBeNull();
  expect(screen.getByText(/^ext:docx/)).toBeTruthy();
  expect(screen.queryByRole("grid")).toBeNull();
});

it("nút Tìm làm như Ctrl K, nút × đóng", async () => {
  const { ipc } = start();
  await screen.findByText("khac");
  fireEvent.click(button("Tìm"));
  expect(document.activeElement).toBe(box());
  await waitFor(() => expect(ipc.searches).toHaveLength(1));
  fireEvent.click(button(/^Đóng tìm kiếm/));
  noBox();
  await screen.findByText("khac");
});

it("Esc đóng tìm kiếm và về Danh sách", async () => {
  const { opened, closed } = await found();
  key("Escape", {}, box());
  noBox();
  expect(closed).toEqual([1001]);
  await screen.findByText("khac");
  expect(opened).toEqual([X]);
});

it("Esc khi con trỏ ở danh sách kết quả cũng đóng", async () => {
  await found();
  fireEvent.click(rowOf("ke khai"));
  key("Escape", {}, screen.getByRole("grid"));
  noBox();
});

it("Esc khi Cài đặt đang mở hoặc đang gõ đường dẫn thì chỉ đóng thứ đó", async () => {
  await found();
  fireEvent.click(button("Cài đặt"));
  key("Escape");
  expect(box().value).toBe("ke");
  key("l", { ctrlKey: true });
  key("Escape", {}, screen.getByRole("textbox", { name: "Đường dẫn" }));
  expect(screen.queryByRole("textbox", { name: "Đường dẫn" })).toBeNull();
  expect(box().value).toBe("ke");
});

it("Esc, Enter, mũi tên khi đang ghép chữ thì không làm gì", async () => {
  const { ipc } = await found();
  ipc.openItem = vi.fn(async () => {});
  for (const k of ["Escape", "Enter", "ArrowDown"]) key(k, { isComposing: true }, box());
  await act(async () => {});
  expect(box().value).toBe("ke");
  expect(picked()).toEqual([]);
  expect(ipc.openItem).not.toHaveBeenCalled();
});

it("mở thư mục rồi Quay lại: về đúng câu, chỗ cuộn và mục đang chọn", async () => {
  const { ipc, opened, closed } = await found({ folders: ["ke khai"] });
  ipc.rowPath = async () => "C:\\x\\Con\\ke khai";
  fireEvent.click(rowOf("ke khai"));
  scroller().scrollTop = 500;
  fireEvent.doubleClick(rowOf("ke khai"));
  await waitFor(() => expect(opened.at(-1)).toBe("C:\\x\\Con\\ke khai"));
  noBox();
  expect(closed).toContain(1001);

  ipc.reopen = { tree: 1 };
  fireEvent.click(button("Quay lại"));
  await waitFor(() => expect(picked()).toEqual(["ke khai"]));
  expect(ipc.searches.at(-1)).toEqual({ path: X, force: false, query: "ke" });
  expect(box().value).toBe("ke");
  expect(document.activeElement).not.toBe(box());
  expect(scroller().scrollTop).toBe(500);
});

it("Quay lại mà đã đọc mới thì không chọn gì, vì id cũ hết nghĩa", async () => {
  const { ipc, opened } = await found({ folders: ["ke khai"] });
  ipc.rowPath = async () => "C:\\x\\ke khai";
  fireEvent.click(rowOf("ke khai"));
  fireEvent.doubleClick(rowOf("ke khai"));
  await waitFor(() => expect(opened).toHaveLength(2));
  fireEvent.click(button("Quay lại"));
  await screen.findByText("ke khai");
  await act(async () => {});
  expect(ipc.searches).toHaveLength(2);
  expect(picked()).toEqual([]);
});

it("Quay lại mà dữ liệu là của một lần đọc khác thì không chọn mục trùng số", async () => {
  const { ipc, opened } = await found({ folders: ["ke khai"] });
  ipc.rowPath = async () => "C:\\x\\ke khai";
  fireEvent.click(rowOf("ke khai"));
  scroller().scrollTop = 500;
  fireEvent.doubleClick(rowOf("ke khai"));
  await waitFor(() => expect(opened).toHaveLength(2));
  ipc.reopen = { tree: 99 };
  fireEvent.click(button("Quay lại"));
  await waitFor(() => expect(ipc.searches).toHaveLength(2));
  await screen.findByText("ke hoach");
  await act(async () => {});
  expect(picked()).toEqual([]);
  expect(scroller().scrollTop).toBe(0);
});

it("bấm đúp mà kết quả dịch dòng giữa hai lần bấm thì không mở file khác", async () => {
  const { ipc } = await found();
  ipc.openItem = vi.fn(async () => {});
  const row = rowOf("ke hoach");
  fireEvent.click(row, { detail: 1 });
  // The browser sends the second click to the same element, which now shows a different file.
  fireEvent.click(rowOf("ke khai"), { detail: 2 });
  fireEvent.doubleClick(rowOf("ke khai"), { detail: 2 });
  await act(async () => {});
  expect(ipc.openItem).not.toHaveBeenCalled();
  fireEvent.click(rowOf("ke khai"), { detail: 1 });
  fireEvent.click(rowOf("ke khai"), { detail: 2 });
  fireEvent.doubleClick(rowOf("ke khai"), { detail: 2 });
  await waitFor(() => expect(ipc.openItem).toHaveBeenCalledTimes(1));
});

it("mở thư mục chứa bằng ô Thư mục và Ctrl Enter", async () => {
  const { ipc, opened } = await found();
  ipc.rowPath = async () => "C:\\x\\Con\\ke khai";
  ipc.findIds = vi.fn(async () => [1]);
  fireEvent.click(rowOf("ke khai").querySelector("button")!);
  await waitFor(() => expect(opened.at(-1)).toBe("C:\\x\\Con"));
  noBox();
  await waitFor(() => expect(picked()).toEqual(["ke khai"]));
  expect(ipc.findIds).toHaveBeenCalledWith(expect.anything(), ["ke khai"]);

  // File is directly inside the searched folder: still switch to List view and select it.
  fireEvent.click(button("Quay lại"));
  await waitFor(() => expect(box().value).toBe("ke"));
  ipc.rowPath = async () => "C:\\x\\ke khai";
  fireEvent.click(await screen.findByText("ke khai"));
  key("Enter", { ctrlKey: true });
  await waitFor(() => noBox());
  await waitFor(() => expect(picked()).toEqual(["ke khai"]));
  expect(opened.at(-1)).toBe(X);
  fireEvent.click(button("Quay lại"));
  expect(box().value).toBe("ke");
});

it("mũi tên xuống từ ô tìm chọn kết quả đầu, Enter mở nó", async () => {
  const { ipc } = await found();
  ipc.openItem = vi.fn(async () => {});
  key("ArrowDown", {}, box());
  await waitFor(() => expect(picked()).toEqual(["ke hoach"]));
  expect(document.activeElement).toBe(screen.getByRole("grid"));
  key("Enter", {}, screen.getByRole("grid"));
  expect(ipc.openItem).toHaveBeenCalledExactlyOnceWith(1001, 0);
});

it("kết quả thêm vào phía trên thì con trỏ vẫn ở mục cũ", async () => {
  const { ipc } = await found();
  key("ArrowDown", {}, box());
  await waitFor(() => expect(picked()).toEqual(["ke hoach"]));
  // The refreshed list has an extra row at the top.
  const rows = ipc.rows;
  ipc.rows = async (session, start, len) => {
    const page = await rows(session, start, len);
    if (session < 1000) return page;
    return { version: 70, total: 3, rows: [{ ...page.rows[0], id: 9, name: "ke dau" }, ...page.rows] };
  };
  ipc.visibleIds = async (_session, ids) => ids;
  act(() => ipc.searchStatus({ version: 70, total: 3 }));
  await screen.findByText("ke dau");
  await waitFor(() => expect(screen.getByRole("grid").getAttribute("aria-activedescendant")).toBe("row-1"));
  key("ArrowDown", {}, screen.getByRole("grid"));
  await waitFor(() => expect(picked()).toEqual(["ke khai"]));
});

it("menu: không đọc lại, và báo khi các mục ở nhiều thư mục", async () => {
  const { ipc, opened } = await found();
  ipc.showContextMenu = async () => "invoked" as never;
  windowsMenu(rowOf("ke khai"));
  await act(async () => {});
  expect(ipc.searches).toHaveLength(1);
  expect(opened).toHaveLength(1);
  ipc.showContextMenu = () => Promise.reject({ code: "invalid", message: "Các mục đang chọn nằm ở nhiều thư mục." });
  windowsMenu(rowOf("ke khai"));
  await waitFor(() => expect(screen.getByRole("status").textContent).toContain("nằm ở nhiều thư mục"));
  // A menu command may have changed the folder, so List view must refresh on return.
  key("Escape", {}, box());
  await waitFor(() => expect(opened).toHaveLength(2));
});

it("F5 đọc lại, Ctrl F về ô tìm", async () => {
  const { ipc, opened } = await found();
  key("F5");
  await waitFor(() => expect(ipc.searches.at(-1)).toEqual({ path: X, force: true, query: "ke" }));
  expect(opened).toHaveLength(1);
  screen.getByRole("button", { name: "Cài đặt" }).focus();
  key("f", { ctrlKey: true });
  expect(document.activeElement).toBe(box());
});

it("đi sang chỗ khác thì rời tìm kiếm", async () => {
  const { opened } = await found();
  fireEvent.click(button("C:"));
  noBox();
  expect(opened.at(-1)).toBe("C:\\");
  fireEvent.click(button("Quay lại"));
  expect(box().value).toBe("ke");
  // Clicking the searched folder itself returns to its List view.
  fireEvent.click(button("x"));
  noBox();
});

it("câu sai báo ngay dưới ô", async () => {
  const { ipc } = await found();
  ipc.searchSetView = () => Promise.reject({ code: "invalid", message: "Không hiểu “size:abc”" });
  fireEvent.change(box(), { target: { value: "size:abc" } });
  expect((await screen.findByRole("alert")).textContent).toBe("Không hiểu “size:abc”");
  expect(rowOf("ke hoach")).toBeTruthy();
});

it("sắp xếp và hiện file ẩn đi vào câu tìm", async () => {
  const { ipc } = await found();
  const setView = vi.spyOn(ipc, "searchSetView");
  fireEvent.click(button(/^Dung lượng/));
  await waitFor(() => expect(setView).toHaveBeenLastCalledWith(1001, { query: "ke", key: "size", desc: true, showHidden: false }));
  act(() => ipc.searchStatus({ hidden: 3 }));
  fireEvent.click(button("Hiện"));
  await waitFor(() => expect(setView).toHaveBeenLastCalledWith(1001, { query: "ke", key: "size", desc: true, showHidden: true }));
});

it("dòng trạng thái", async () => {
  const { ipc } = await found();
  const line = () => document.querySelector(".search-status")!.textContent;
  expect(line()).toBe("2 kết quả trong 3 mục");
  const say = (over: Parameters<typeof ipc.searchStatus>[0]) => {
    act(() => ipc.searchStatus(over));
    return line();
  };
  expect(say({ phase: "reading", read: 804771 })).toBe("Đang đọc… 804.771 mục, 2 kết quảDừng");
  const stop = vi.spyOn(ipc, "searchStop");
  fireEvent.click(button("Dừng"));
  expect(stop).toHaveBeenCalledWith(1001);
  expect(say({ phase: "stopped" })).toBe("Đã dừng, kết quả có thể thiếu. 2 kết quả");
  expect(say({ hidden: 4, unreadable: 2 })).toBe("2 kết quả và 4 mục ẩn trong 3 mục, 2 thư mục không đọc đượcHiện");
  expect(say({ stale: true })).toBe("2 kết quả trong 3 mục. Có thể đã cũ, F5 để đọc lại");
  expect(say({ total: 0 })).toBe("0 kết quả trong 3 mục");
  expect(screen.getByText("Không có mục nào khớp “ke”")).toBeTruthy();
  say({ total: 0, phase: "reading" });
  expect(screen.getByText("Đang đọc, chưa thấy mục nào khớp")).toBeTruthy();
});

it("dùng lại dữ liệu cũ thì ghi giờ đọc", async () => {
  const { ipc } = start();
  ipc.reopen = { gap: true };
  await search("ke");
  act(() => ipc.searchStatus({ finishedMs: new Date(2026, 11, 25, 9, 5).getTime() }));
  expect(document.querySelector(".search-status")!.textContent).toContain("Đọc lúc 09:05, F5 để đọc lại");
});

it("không đọc được thư mục: Thử lại và Lên thư mục cha", async () => {
  const { ipc, opened } = await found();
  act(() => ipc.searchEvent({ type: "failed", error: { code: "notFound", message: "Thư mục không còn." } }));
  expect(screen.getByText("Thư mục không còn.")).toBeTruthy();
  fireEvent.click(button("Thử lại"));
  await waitFor(() => expect(ipc.searches.at(-1)!.force).toBe(true));
  await screen.findByText("ke hoach");
  act(() => ipc.searchEvent({ type: "failed", error: { code: "notFound", message: "Thư mục không còn." } }));
  fireEvent.click(screen.getAllByRole("button", { name: "Lên thư mục cha" }).at(-1)!);
  expect(opened.at(-1)).toBe("C:\\");
});

/** Open Space map with its commands recorded in call order. */
async function onMap() {
  const ctx = new Proxy({ measureText: () => ({ width: 0 }) } as Record<string, unknown>, { get: (target, name: string) => target[name] ?? (() => {}) });
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation((() => ctx) as never);
  const app = start({ folders: ["ke khai"] });
  const calls: string[] = [];
  const { spaceOpen, spaceClose, searchOpen, closeDir } = app.ipc;
  app.ipc.spaceOpen = (path, force, on) => (calls.push(`mở bản đồ ${path} ${force}`), spaceOpen(path, force, on));
  app.ipc.spaceClose = () => (calls.push("đóng bản đồ"), spaceClose());
  app.ipc.searchOpen = (path, force, view, on) => (calls.push(`tìm ${path}`), searchOpen(path, force, view, on));
  app.ipc.closeDir = (session) => (session > 1000 && calls.push("đóng tìm"), closeDir(session));
  await screen.findByText("khac");
  fireEvent.click(button("Bản đồ"));
  await waitFor(() => expect(calls).toHaveLength(1));
  return { ...app, calls };
}
const map = () => screen.queryByRole("application", { name: "Bản đồ dung lượng" });
const pressed = () => ["Danh sách", "Bản đồ"].filter((name) => button(name).getAttribute("aria-pressed") === "true");

it("Ctrl K ở Bản đồ: đóng Bản đồ trước rồi mới tìm, Esc về lại Bản đồ", async () => {
  const { calls } = await onMap();
  key("k", { ctrlKey: true });
  await waitFor(() => expect(calls).toEqual([`mở bản đồ ${X} false`, "đóng bản đồ", `tìm ${X}`]));
  expect(map()).toBeNull();
  expect(pressed()).toEqual([]);
  expect(document.activeElement).toBe(box());
  expect(button("Hiện file ẩn").disabled).toBe(false);
  fireEvent.change(box(), { target: { value: "ke" } });
  await screen.findByText("ke hoach");
  key("Escape", {}, box());
  await waitFor(() => expect(calls.slice(3)).toEqual(["đóng tìm", `mở bản đồ ${X} false`]));
  noBox();
  expect(document.activeElement).toBe(map());
  expect(pressed()).toEqual(["Bản đồ"]);
});

it("đang tìm mà bấm Danh sách hay Bản đồ thì rời tìm kiếm", async () => {
  const { calls } = await onMap();
  key("k", { ctrlKey: true });
  await waitFor(() => expect(calls).toHaveLength(3));
  fireEvent.click(button("Danh sách"));
  noBox();
  await screen.findByText("khac");
  expect(pressed()).toEqual(["Danh sách"]);
  key("k", { ctrlKey: true });
  await waitFor(() => expect(calls.at(-1)).toBe(`tìm ${X}`));
  fireEvent.click(button("Bản đồ"));
  noBox();
  expect(map()).toBeTruthy();
  await waitFor(() => expect(calls.slice(-2)).toEqual(["đóng tìm", `mở bản đồ ${X} false`]));
});

it("mở kết quả khi tìm từ Bản đồ thì sang Danh sách", async () => {
  const { ipc, opened } = await onMap();
  key("k", { ctrlKey: true });
  fireEvent.change(box(), { target: { value: "ke" } });
  ipc.rowPath = async () => "C:\\x\\ke khai";
  fireEvent.click(await screen.findByText("ke khai"));
  fireEvent.doubleClick(rowOf("ke khai"));
  await waitFor(() => expect(opened.at(-1)).toBe("C:\\x\\ke khai"));
  expect(pressed()).toEqual(["Danh sách"]);
  expect(map()).toBeNull();
  // Same for Open file location, even when it is the searched folder.
  fireEvent.click(button("Bản đồ"));
  fireEvent.click(button("Quay lại"));
  await waitFor(() => expect(box().value).toBe("ke"));
  ipc.findIds = async () => [1];
  fireEvent.click((await screen.findByText("ke khai")).closest("[role=row]")!.querySelector("button")!);
  await waitFor(() => noBox());
  await waitFor(() => expect(picked()).toEqual(["ke khai"]));
  expect(pressed()).toEqual(["Danh sách"]);
});

it("F5 khi tìm từ Bản đồ thì đọc lại kết quả, không quét lại Bản đồ", async () => {
  const { ipc, calls } = await onMap();
  key("k", { ctrlKey: true });
  await waitFor(() => expect(calls).toHaveLength(3));
  key("F5");
  await waitFor(() => expect(ipc.searches.at(-1)!.force).toBe(true));
  expect(calls.filter((c) => c.startsWith("mở bản đồ"))).toHaveLength(1);
});

it("đóng tìm kiếm thì Danh sách còn nguyên mục đang chọn và chỗ cuộn", async () => {
  const { ipc, opened } = start();
  fireEvent.click(await screen.findByText("ke khai"));
  scroller().scrollTop = 300;
  await search("ke");
  await screen.findByText("ke hoach");
  key("Escape", {}, box());
  await waitFor(() => expect(picked()).toEqual(["ke khai"]));
  expect(scroller().scrollTop).toBe(300);
  expect(opened).toHaveLength(1);

  // After running a menu command, refresh while keeping position.
  await search("ke");
  ipc.showContextMenu = async () => "invoked" as never;
  ipc.findIds = async () => [1];
  windowsMenu(await screen.findByText("ke hoach"));
  await act(async () => {});
  key("Escape", {}, box());
  await waitFor(() => expect(opened).toHaveLength(2));
  await waitFor(() => expect(picked()).toEqual(["ke khai"]));
  expect(scroller().scrollTop).toBe(300);
});

it("hỏi về mục đang chọn mà phiên vừa đóng thì bỏ qua, không rơi lỗi ra ngoài", async () => {
  // Vitest fails automatically on unhandled errors.
  const { ipc, opened } = await found({ folders: ["ke khai"] });
  const gone = vi.fn(async () => Promise.reject({ code: "notFound", message: "Thư mục này đã đóng." }));
  ipc.rowPath = async () => "C:\\x\\ke khai";
  fireEvent.click(rowOf("ke khai"));
  Object.assign(ipc, { visibleIds: gone, idsIn: gone, findIds: gone });
  fireEvent.change(box(), { target: { value: "k" } });
  await waitFor(() => expect(gone).toHaveBeenCalledTimes(1));
  fireEvent.click(rowOf("ke hoach"), { shiftKey: true });
  expect(gone).toHaveBeenCalledTimes(2);
  fireEvent.click(rowOf("ke khai"));
  fireEvent.doubleClick(rowOf("ke khai"));
  await waitFor(() => expect(opened).toHaveLength(2));
  ipc.reopen = { tree: 1 };
  fireEvent.click(button("Quay lại"));
  await waitFor(() => expect(ipc.searches).toHaveLength(2));
  await screen.findByText("ke hoach");
  // Open file location: List view finds the item again by name.
  key("Enter", { ctrlKey: true });
  fireEvent.click(rowOf("ke khai").querySelector("button")!);
  await waitFor(() => expect(opened.length).toBeGreaterThan(2));
  await act(async () => void (await new Promise((r) => setTimeout(r, 50))));
});
