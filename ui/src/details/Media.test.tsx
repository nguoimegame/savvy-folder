import { act, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { type Row } from "../ipc";
import { fakeIpc } from "../listing/fakeIpc";
import { Media } from "./Media";

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

const row: Row = { id: 0, name: "a.pdf", ext: "pdf", kind: "file", size: 1, modifiedMs: 0, cloudOnly: false };
const src = () => screen.getByTitle("Xem PDF").getAttribute("src");

it("PDF chỉ nạp sau khi menu chuột phải kịp vẽ", () => {
  render(<Media ipc={fakeIpc(["a.pdf"])} session={1} row={row} />);
  act(() => void vi.advanceTimersByTime(99));
  expect(src()).toBeNull();
  act(() => void vi.advanceTimersByTime(1));
  expect(src()).toBe("http://sfe-file.localhost/1/0");
});

it("chọn file khác trước khi PDF nạp thì thôi nạp", () => {
  const { unmount } = render(<Media ipc={fakeIpc(["a.pdf"])} session={1} row={row} />);
  unmount();
  expect(vi.getTimerCount()).toBe(0);
});
