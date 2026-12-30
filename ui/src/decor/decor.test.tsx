import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { App } from "../App";
import { fakeIpc } from "../listing/fakeIpc";
import { Sidebar } from "../nav/Sidebar";

const art = () => document.querySelector("main > .state .art")?.getAttribute("class");
const matchMedia = window.matchMedia;
afterEach(() => {
  window.matchMedia = matchMedia;
  delete (Element.prototype as Partial<Element>).animate;
});

it("mỗi màn không có gì để hiện có hình riêng", async () => {
  const { unmount } = render(<App ipc={fakeIpc([])} initialPath={"C:\\x"} />);
  await screen.findByText("Thư mục này đang trống");
  expect(art()).toBe("art art-empty");
  unmount();

  const { unmount: close } = render(<App ipc={fakeIpc(["a.txt"])} initialPath={"C:\\x"} />);
  await screen.findByText("a.txt");
  fireEvent.change(screen.getByLabelText("Lọc theo tên"), { target: { value: "zzz" } });
  await screen.findByText("Không có mục nào khớp “zzz”");
  expect(art()).toBe("art art-nomatch");
  close();

  render(<App ipc={fakeIpc([], { fail: { code: "denied", message: "Không vào được" } })} initialPath={"C:\\x"} />);
  await screen.findByText("Không vào được");
  expect(art()).toBe("art art-error");
});

it("ổ dùng từ 90% thì báo bằng màu", async () => {
  const ipc = fakeIpc([]);
  const drive = (path: string, free: number) => ({ path, free, total: 100 });
  ipc.places = async () => ({ folders: [], pinned: [], wsl: [], drives: [drive("C:\\", 10), drive("D:\\", 11)] });
  render(<Sidebar showHidden={false} ipc={ipc} path={"C:\\x"} pins={0} onGo={() => {}} onNewTab={() => {}} onNewWindow={() => {}} onFreeSpace={() => {}} onApps={() => {}} onPerformance={() => {}} onPinned={() => {}} onError={() => {}} />);
  await screen.findByText("C:");
  expect([...document.querySelectorAll(".meter")].map((m) => m.className)).toEqual(["meter full", "meter"]);
});

it("bấm nút thì gợn sóng, trừ khi Windows tắt hiệu ứng", async () => {
  const animate = vi.fn();
  Element.prototype.animate = animate;
  render(<App ipc={fakeIpc(["a.txt"])} initialPath={"C:\\x"} />);
  const row = await screen.findByText("a.txt");
  fireEvent.pointerDown(row, { button: 0 });
  expect(animate).not.toHaveBeenCalled();
  const settings = screen.getByRole("button", { name: "Cài đặt" });
  fireEvent.pointerDown(settings, { button: 0 });
  expect(animate).toHaveBeenCalledTimes(1);

  window.matchMedia = (query) => ({ ...matchMedia(query), matches: query.includes("reduced-motion") });
  fireEvent.pointerDown(settings, { button: 0 });
  expect(animate).toHaveBeenCalledTimes(1);
});
