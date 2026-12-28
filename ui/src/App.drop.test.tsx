import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import type { Dropping } from "./ipc";
import { fakeIpc } from "./listing/fakeIpc";

function start() {
  const ipc = fakeIpc(["con", "a.txt"], { folders: ["con"] });
  let send: (drop: Dropping) => void = () => {};
  ipc.onDrop = async (handler) => ((send = handler), () => {});
  ipc.fileDrop = vi.fn(ipc.fileDrop);
  ipc.fileDestroy = vi.fn(ipc.fileDestroy);
  ipc.fileRedo = vi.fn(ipc.fileRedo);
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  const at = (element: Element, type: Dropping["type"] = "drop") => {
    document.elementFromPoint = () => element;
    act(() => send({ type, paths: ["D:\\ngoai.txt"], x: 1, y: 1 }));
  };
  return { ipc, at };
}
const rowOf = (name: string) => screen.getByRole("row", { name: new RegExp(`(^| )${name}`) });
const press = (key: string, more = {}) => fireEvent.keyDown(document.body, { key, ...more });

it("thả lên thư mục trong bảng, lên chỗ trống, hay lên đường dẫn thì vào đúng nơi", async () => {
  const { ipc, at } = start();
  await screen.findByText("a.txt");
  at(rowOf("con"), "over");
  expect(rowOf("con").classList.contains("drop-over")).toBe(true);
  at(rowOf("con"));
  expect(ipc.fileDrop).toHaveBeenLastCalledWith(["D:\\ngoai.txt"], { session: 1, id: 0 });
  expect(rowOf("con").classList.contains("drop-over")).toBe(false);
  at(rowOf("a\\.txt"));
  expect(ipc.fileDrop).toHaveBeenLastCalledWith(["D:\\ngoai.txt"], { session: 1 });
  at(screen.getByRole("navigation", { name: "Đường dẫn hiện tại" }).querySelector("[data-drop]")!);
  expect(ipc.fileDrop).toHaveBeenLastCalledWith(["D:\\ngoai.txt"], { path: "C:\\" });
});

it("Shift Delete hỏi trước, Hủy thì thôi, xác nhận mới xóa; Ctrl Y làm lại", async () => {
  const { ipc } = start();
  await screen.findByText("a.txt");
  fireEvent.click(rowOf("a\\.txt"));
  press("Delete", { shiftKey: true });
  expect(screen.getByRole("dialog", { name: "Xóa vĩnh viễn" }).textContent).toContain("a.txt");
  expect(document.activeElement?.textContent).toBe("Hủy");
  fireEvent.click(screen.getByRole("button", { name: "Hủy" }));
  expect(ipc.fileDestroy).not.toHaveBeenCalled();
  press("Delete", { shiftKey: true });
  fireEvent.click(screen.getByRole("button", { name: "Xóa vĩnh viễn" }));
  expect(ipc.fileDestroy).toHaveBeenCalledWith(1, [1]);
  press("y", { ctrlKey: true });
  expect(ipc.fileRedo).toHaveBeenCalledWith(1);
});
