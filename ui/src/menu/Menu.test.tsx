import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import type { LoadedMenu, MenuItem } from "../ipc";
import { ItemMenu, type Shell } from "./ItemMenu";
import { type Entry, Menu, place } from "./Menu";

afterEach(() => vi.useRealTimers());
const key = (k: string) => fireEvent.keyDown(document.activeElement!, { key: k });
const item = (name: string) => screen.getByRole("menuitem", { name });
const focused = () => document.activeElement!.getAttribute("aria-label");

function open(entries: Entry[]) {
  const onClose = vi.fn();
  render(<Menu at={{ x: 10, y: 10 }} label="Thử" entries={entries} onClose={onClose} />);
  return onClose;
}
const three = (run = vi.fn()): Entry[] => [
  { label: "A", run },
  "-",
  { label: "Mờ", disabled: true, run },
  { label: "Con", items: [{ label: "B", run }, { label: "C", run }] },
];

it("chọn chỗ: đủ thì mở về sau, hết chỗ thì lật lại, chật quá thì sát mép", () => {
  expect(place(100, 100, 200, 1000)).toBe(100);
  expect(place(900, 900, 200, 1000)).toBe(700);
  expect(place(100, 100, 980, 1000)).toBe(4);
  expect(place(100, 100, 2000, 1000)).toBe(4);
});

it("phím mũi tên bỏ qua mục mờ và vạch ngăn, đi vòng", () => {
  open(three());
  key("ArrowDown");
  expect(focused()).toBe("A");
  key("ArrowDown");
  expect(focused()).toBe("Con");
  key("ArrowDown");
  expect(focused()).toBe("A");
  key("ArrowUp");
  expect(focused()).toBe("Con");
  key("Home");
  expect(focused()).toBe("A");
});

it("mũi tên phải vào menu con, trái và Esc lùi về, Esc nữa thì đóng", () => {
  const onClose = open(three());
  key("End");
  key("ArrowRight");
  expect(focused()).toBe("B");
  key("ArrowLeft");
  expect(focused()).toBe("Con");
  key("ArrowRight");
  key("Escape");
  expect([screen.getAllByRole("menu").length, focused()]).toEqual([1, "Con"]);
  expect(onClose).not.toHaveBeenCalled();
  key("Escape");
  expect(onClose).toHaveBeenCalledOnce();
});

it("rê chuột mở menu con sau một nhịp, bấm lệnh trong đó thì chạy và đóng", () => {
  vi.useFakeTimers();
  const run = vi.fn();
  const onClose = open(three(run));
  fireEvent.mouseEnter(item("Con"));
  expect(screen.queryByRole("menuitem", { name: "C" })).toBeNull();
  act(() => vi.advanceTimersByTime(200));
  fireEvent.mouseDown(item("C"));
  expect(onClose).not.toHaveBeenCalled();
  fireEvent.click(item("C"));
  expect([run.mock.calls.length, onClose.mock.calls.length]).toEqual([1, 1]);
});

it("bấm ra ngoài, cuộn, đổi cỡ hay rời cửa sổ thì đóng", () => {
  const onClose = open(three());
  fireEvent.mouseDown(item("A"));
  fireEvent.wheel(item("A"));
  expect(onClose).not.toHaveBeenCalled();
  fireEvent.mouseDown(document.body);
  fireEvent.wheel(document.body);
  fireEvent(window, new Event("resize"));
  fireEvent.blur(window);
  expect(onClose).toHaveBeenCalledTimes(4);
});

it("đóng bằng phím thì trả con trỏ về chỗ cũ", () => {
  render(<button type="button">trước</button>);
  const before = screen.getByRole("button", { name: "trước" });
  before.focus();
  open(three());
  expect(document.activeElement).toBe(screen.getByRole("menu"));
  key("Escape");
  expect(document.activeElement).toBe(before);
});

const loaded = (id: number, title: string, over: Partial<MenuItem> = {}): MenuItem => ({ id, title, separator: false, disabled: false, checked: false, icon: null, children: [], ...over });

function items() {
  let answer!: (menu: LoadedMenu) => void;
  let refuse!: (e: unknown) => void;
  const shell = {
    load: vi.fn(() => new Promise<LoadedMenu>((yes, no) => ([answer, refuse] = [yes, no]))),
    release: vi.fn(async () => {}),
    run: vi.fn(),
    properties: vi.fn(),
    full: vi.fn(),
  } satisfies Shell;
  const view = render(<ItemMenu at={{ x: 0, y: 0 }} commands={[{ label: "Mở" }]} shell={shell} onClose={() => view.unmount()} />);
  return { shell, unmount: view.unmount, answer: (menu: LoadedMenu) => act(async () => answer(menu)), refuse: (e: unknown) => act(async () => refuse(e)) };
}

it("hiện ngay lệnh của app, lệnh của app khác thế chỗ lời đang tải", async () => {
  const { shell, answer } = items();
  const before = screen.getAllByRole("menuitem").map((i) => i.textContent);
  expect(before[0]).toBe("Mở");
  fireEvent.click(item("Ứng dụng khác"));
  screen.getByText("Đang tải…");
  await answer({ token: 7, items: [loaded(0, "", { separator: true }), loaded(0, "WinRAR", { icon: "data:image/png;base64,x", children: [loaded(12, "Nén")] })] });
  expect(screen.queryByText("Đang tải…")).toBeNull();
  // When opened via keyboard, focus the first item as soon as it is available.
  expect(focused()).toBe("WinRAR");
  expect(item("WinRAR").querySelector("img")!.getAttribute("src")).toContain("data:image/png");
  fireEvent.click(item("WinRAR"));
  fireEvent.click(item("Nén"));
  expect(shell.run).toHaveBeenCalledExactlyOnceWith(7, 12);
  await act(async () => {});
  // Command already claimed the menu; releasing again could race with it.
  expect(shell.release).not.toHaveBeenCalled();
});

it("đóng mà không chọn thì thả menu, kể cả khi nạp xong muộn", async () => {
  const first = items();
  await first.answer({ token: 1, items: [] });
  first.unmount();
  await act(async () => {});
  expect(first.shell.release).toHaveBeenCalledExactlyOnceWith(1);
  const late = items();
  late.unmount();
  await late.answer({ token: 2, items: [] });
  expect(late.shell.release).toHaveBeenCalledExactlyOnceWith(2);
});

it("nạp lỗi hay không có lệnh nào thì nói rõ, lệnh của app vẫn dùng được", async () => {
  const bad = items();
  fireEvent.click(item("Ứng dụng khác"));
  await bad.refuse({ code: "unsupported", message: "Các mục nằm ở nhiều thư mục." });
  screen.getByText("Các mục nằm ở nhiều thư mục.");
  expect((item("Mở") as HTMLButtonElement).disabled).toBe(false);
  bad.unmount();
  const none = items();
  fireEvent.click(item("Ứng dụng khác"));
  await none.answer({ token: 3, items: [] });
  screen.getByText("Không có lệnh nào khác");
});
