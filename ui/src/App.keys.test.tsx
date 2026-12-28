import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

afterEach(() => (localStorage.clear(), vi.useRealTimers()));

async function start() {
  const ipc = fakeIpc(["a.txt"]);
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  await screen.findByText("a.txt");
  return ipc;
}
const layout = () => screen.getByRole("grid").dataset.layout;

it("F4 vào thanh địa chỉ, F11 bật tắt toàn màn hình", async () => {
  const ipc = await start();
  const full = vi.spyOn(ipc, "toggleFullscreen");
  fireEvent.keyDown(document.body, { key: "F11" });
  expect(full).toHaveBeenCalledOnce();
  fireEvent.keyDown(document.body, { key: "F4" });
  expect((document.activeElement as HTMLInputElement).value).toBe("C:\\x");
});

it("Ctrl lăn chuột đổi cỡ xem, không để WebView2 phóng to cả trang", async () => {
  await start();
  const grid = screen.getByRole("grid");
  expect(fireEvent.wheel(grid, { ctrlKey: true, deltaY: -100 })).toBe(false);
  expect(layout()).toBe("list");
  fireEvent.wheel(grid, { ctrlKey: true, deltaY: 100 });
  expect(layout()).toBe("details");
  expect(fireEvent.wheel(grid, { deltaY: -100 })).toBe(true);
  expect(layout()).toBe("details");
});

it("cắm thêm ổ thì cột trái tự đọc lại", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const ipc = fakeIpc(["a.txt"]);
  let mask = 0b100;
  ipc.driveMask = async () => mask;
  const places = vi.spyOn(ipc, "places");
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  await screen.findByText("a.txt");
  await act(() => vi.advanceTimersByTimeAsync(5000));
  const before = places.mock.calls.length;
  mask = 0b1100;
  await act(() => vi.advanceTimersByTimeAsync(2500));
  expect(places.mock.calls.length).toBe(before + 1);
});
