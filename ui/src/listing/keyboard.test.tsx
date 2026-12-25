import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { useState } from "react";
import { expect, it, vi } from "vitest";
import type { Row } from "../ipc";
import { FileTable } from "./FileTable";
import { fakeIpc, view } from "./fakeIpc";
import { useListing } from "./useListing";

function Harness({ names, onOpen }: { names: string[]; onOpen?: (row: Row) => void }) {
  const [ipc] = useState(() => fakeIpc(names));
  const [selected, setSelected] = useState(new Set<number>());
  const listing = useListing(ipc, "C:\\x", view());
  return (
    <>
      <input aria-label="ô khác" />
      <output>{[...selected].sort((a, b) => a - b).join(",")}</output>
      <FileTable listing={listing} selected={selected} onSelect={setSelected} onOpen={onOpen ?? (() => {})} onContextMenu={() => {}} onDragOut={() => {}} sort={view()} onSort={() => {}} />
    </>
  );
}

const files = (n: number) => Array.from({ length: n }, (_, i) => `f${i}`);
const chosen = () => screen.getByRole("status").textContent;
const key = (k: string, more: object = {}) => fireEvent.keyDown(document.body, { key: k, ...more });
const ready = (names = files(10), onOpen?: (row: Row) => void) => {
  render(<Harness names={names} onOpen={onOpen} />);
  return screen.findByText("f0");
};

it("mũi tên chọn từng dòng, Shift kéo dài dải chọn", async () => {
  await ready();
  key("ArrowDown");
  await waitFor(() => expect(chosen()).toBe("0"));
  key("ArrowDown");
  await waitFor(() => expect(chosen()).toBe("1"));
  key("ArrowDown", { shiftKey: true });
  key("ArrowDown", { shiftKey: true });
  await waitFor(() => expect(chosen()).toBe("1,2,3"));
  key("ArrowUp", { shiftKey: true });
  await waitFor(() => expect(chosen()).toBe("1,2"));
});

it("End tới dòng chưa tải vẫn chọn được, Home quay lại", async () => {
  await ready(files(5000));
  key("End");
  await waitFor(() => expect(chosen()).toBe("4999"));
  key("Home");
  await waitFor(() => expect(chosen()).toBe("0"));
});

it("Ctrl A chọn hết, Esc bỏ chọn", async () => {
  await ready(files(1000));
  key("a", { ctrlKey: true });
  await waitFor(() => expect(chosen().split(",")).toHaveLength(1000));
  key("Escape");
  expect(chosen()).toBe("");
});

it("Enter mở mục đang chọn", async () => {
  const open = vi.fn();
  await ready(files(10), open);
  fireEvent.click(screen.getByText("f3"));
  key("Enter");
  expect(open).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ id: 3 }));
});

it("Shift + bấm chọn cả dải", async () => {
  await ready();
  fireEvent.click(screen.getByText("f6"));
  fireEvent.click(screen.getByText("f3"), { shiftKey: true });
  await waitFor(() => expect(chosen()).toBe("3,4,5,6"));
});

it("đang gõ trong ô nhập thì phím không điều khiển danh sách", async () => {
  await ready();
  const box = screen.getByRole("textbox", { name: "ô khác" });
  for (const k of ["ArrowDown", "Enter", "a"]) fireEvent.keyDown(box, { key: k, ctrlKey: k === "a" });
  await Promise.resolve();
  expect(chosen()).toBe("");
});

it("phím Menu trên bảng mở menu cho các mục đang chọn", async () => {
  const menu = vi.fn();
  function WithMenu() {
    const [ipc] = useState(() => fakeIpc(files(5)));
    const [selected, setSelected] = useState(new Set<number>());
    const listing = useListing(ipc, "C:\\x", view());
    return <FileTable listing={listing} selected={selected} onSelect={setSelected} onOpen={() => {}} onContextMenu={menu} onDragOut={() => {}} sort={view()} onSort={() => {}} />;
  }
  render(<WithMenu />);
  fireEvent.click(await screen.findByText("f2"));
  fireEvent.contextMenu(screen.getByRole("grid"));
  expect(menu).toHaveBeenCalledExactlyOnceWith([2], { x: expect.any(Number), y: expect.any(Number) });
});

it("vị trí cần tới của thứ tự cũ thì bỏ qua", async () => {
  function WithReveal({ version }: { version: number }) {
    const [ipc] = useState(() => fakeIpc(files(10)));
    const [selected, setSelected] = useState(new Set<number>());
    const listing = useListing(ipc, "C:\\x", view());
    return (
      <>
        <output>{[...selected].join(",")}</output>
        <FileTable listing={listing} selected={selected} onSelect={setSelected} onOpen={() => {}} onContextMenu={() => {}} onDragOut={() => {}} sort={view()} onSort={() => {}} reveal={{ at: 6, version }} />
      </>
    );
  }
  render(<WithReveal version={99} />);
  await screen.findByText("f0");
  key("ArrowDown");
  await waitFor(() => expect(chosen()).toBe("0"));
});
