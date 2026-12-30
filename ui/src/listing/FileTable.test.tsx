import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { useState } from "react";
import { expect, it, vi } from "vitest";
import type { Ipc } from "../ipc";
import { FileTable } from "./FileTable";
import { fakeIpc, view } from "./fakeIpc";
import { useListing } from "./useListing";

function Harness({ ipc, onContextMenu, onDragOut }: { ipc: Ipc; onContextMenu?: (ids: number[]) => void; onDragOut?: (ids: number[]) => void }) {
  const [v, setV] = useState(view());
  const [selected, setSelected] = useState(new Set<number>());
  const listing = useListing(ipc, "C:\\x", v);
  return (
    <FileTable listing={listing} selected={selected} onSelect={setSelected} onOpen={() => {}} onContextMenu={onContextMenu ?? (() => {})} onDragOut={onDragOut ?? (() => {})} sort={v} onSort={() => setV(view({ desc: !v.desc }))} />
  );
}

const files = (n: number) => Array.from({ length: n }, (_, i) => `f${i}`);
const selectedRows = () => screen.getAllByRole("row").filter((r) => r.getAttribute("aria-selected") === "true");

it("giữ mục đang chọn khi đổi thứ tự", async () => {
  render(<Harness ipc={fakeIpc(files(10))} />);
  fireEvent.click(await screen.findByText("f7"));
  fireEvent.click(screen.getByRole("button", { name: /^Tên/ }));
  await waitFor(() => expect(screen.getAllByRole("row")[1].textContent).toContain("f9"));
  expect(selectedRows().map((r) => r.textContent)).toEqual([expect.stringContaining("f7")]);
});

it("chỉ vẽ dòng nhìn thấy", async () => {
  render(<Harness ipc={fakeIpc(files(100_000))} />);
  await screen.findByText("f0");
  const drawn = screen.getAllByRole("row").length;
  expect(drawn).toBeGreaterThan(5);
  expect(drawn).toBeLessThanOrEqual(50);
});

it("bấm phải dòng chưa chọn thì chọn riêng dòng đó rồi mở menu", async () => {
  const menu = vi.fn();
  render(<Harness ipc={fakeIpc(files(10))} onContextMenu={menu} />);
  fireEvent.click(await screen.findByText("f1"));
  fireEvent.contextMenu(screen.getByText("f4"));
  expect(menu).toHaveBeenCalledWith([4], { x: expect.any(Number), y: expect.any(Number) });
  expect(selectedRows().map((r) => r.textContent)).toEqual([expect.stringContaining("f4")]);
});

it("bấm phải trong nhóm đang chọn thì mở menu cho cả nhóm", async () => {
  const menu = vi.fn();
  render(<Harness ipc={fakeIpc(files(10))} onContextMenu={menu} />);
  fireEvent.click(await screen.findByText("f1"));
  fireEvent.click(screen.getByText("f3"), { ctrlKey: true });
  fireEvent.contextMenu(screen.getByText("f3"));
  expect(menu).toHaveBeenCalledWith([1, 3], { x: expect.any(Number), y: expect.any(Number) });
  expect(selectedRows()).toHaveLength(2);
});

/** Press and hold on a row, then move the pointer by `distance` px. */
const pull = (el: Element, distance: number) => {
  fireEvent.mouseDown(el, { button: 0, buttons: 1, clientX: 50, clientY: 50 });
  fireEvent.mouseMove(el, { buttons: 1, clientX: 50 + distance, clientY: 50 });
};

it("kéo cả nhóm đang chọn", async () => {
  const drag = vi.fn();
  render(<Harness ipc={fakeIpc(files(10))} onDragOut={drag} />);
  fireEvent.click(await screen.findByText("f1"));
  fireEvent.click(screen.getByText("f2"), { ctrlKey: true });
  fireEvent.click(screen.getByText("f3"), { ctrlKey: true });
  pull(screen.getByText("f2"), 20);
  expect(drag).toHaveBeenCalledExactlyOnceWith([1, 2, 3]);
});

it("kéo dòng chưa chọn thì chỉ dòng đó", async () => {
  const drag = vi.fn();
  render(<Harness ipc={fakeIpc(files(10))} onDragOut={drag} />);
  fireEvent.click(await screen.findByText("f1"));
  pull(screen.getByText("f5"), 20);
  fireEvent.mouseMove(screen.getByText("f5"), { buttons: 1, clientX: 90, clientY: 50 });
  expect(drag).toHaveBeenCalledExactlyOnceWith([5]);
});

it("di dưới 5 px vẫn là bấm", async () => {
  const drag = vi.fn();
  render(<Harness ipc={fakeIpc(files(10))} onDragOut={drag} />);
  const row = await screen.findByText("f4");
  pull(row, 3);
  fireEvent.mouseUp(row);
  fireEvent.click(row);
  expect(drag).not.toHaveBeenCalled();
  expect(selectedRows()).toHaveLength(1);
});
