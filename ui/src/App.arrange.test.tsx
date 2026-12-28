import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { App } from "./App";
import type { Dropping, Places } from "./ipc";
import { fakeIpc } from "./listing/fakeIpc";

afterEach(() => localStorage.clear());

const tabs = () => screen.getAllByRole("tab");
const titles = () => tabs().map((t) => t.title);
const drag = (from: Element, to: Element, at = { clientX: 0, clientY: 0 }) => {
  fireEvent.mouseDown(from, { button: 0 });
  fireEvent.mouseUp(to, { button: 0, ...at });
};

async function start() {
  const ipc = fakeIpc(["a.txt"]);
  render(<App ipc={ipc} initialPath={"C:\\x\\y"} />);
  await screen.findByText("a.txt");
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  await waitFor(() => expect(tabs()).toHaveLength(2));
  fireEvent.click(screen.getByRole("button", { name: "Lên thư mục cha" }));
  expect(titles()).toEqual(["C:\\x\\y", "C:\\x"]);
  return ipc;
}

it("kéo tab để đổi chỗ", async () => {
  await start();
  drag(tabs()[1], tabs()[0]);
  expect(titles()).toEqual(["C:\\x", "C:\\x\\y"]);
  expect(tabs()[0].getAttribute("aria-selected")).toBe("true");
});

it("kéo tab ra khỏi thanh thì thành cửa sổ mới", async () => {
  const ipc = await start();
  const open = vi.spyOn(ipc, "newWindow");
  drag(tabs()[0], document.body, { clientX: 100, clientY: 400 });
  expect(open).toHaveBeenCalledExactlyOnceWith("C:\\x\\y");
  expect(titles()).toEqual(["C:\\x"]);
});

it("cột trái: kéo đổi thứ tự mục ghim, thả thư mục vào chỗ trống thì ghim", async () => {
  const ipc = fakeIpc(["a.txt"]);
  const places: Places = { folders: [], pinned: [{ name: "một", path: "C:\\1" }, { name: "hai", path: "C:\\2" }], drives: [], wsl: [] };
  ipc.places = async () => places;
  const move = vi.spyOn(ipc, "movePin");
  const pin = vi.spyOn(ipc, "pin");
  ipc.missingDirs = async (paths) => paths.filter((p) => p.endsWith(".txt"));
  let send: (drop: Dropping) => void = () => {};
  ipc.onDrop = async (handler) => ((send = handler), () => {});
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  drag(await screen.findByRole("button", { name: "hai" }), screen.getByRole("button", { name: "một" }));
  expect(move).toHaveBeenCalledExactlyOnceWith("C:\\2", "C:\\1");
  document.elementFromPoint = () => screen.getByText("Đã ghim");
  await act(async () => send({ type: "drop", paths: ["D:\\kho", "D:\\a.txt"], x: 1, y: 1 }));
  expect(pin.mock.calls).toEqual([["D:\\kho"]]);
});
