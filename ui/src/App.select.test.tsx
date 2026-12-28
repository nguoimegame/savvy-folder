import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

afterEach(() => localStorage.clear());

const NAMES = ["a.txt", "b.txt", "bc.txt", "d.txt"];
function start() {
  const ipc = fakeIpc(NAMES);
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  return { ipc };
}
const rowOf = (name: string) => screen.getByRole("row", { name: new RegExp(`(^| )${name}`) });
const chosen = () => NAMES.filter((n) => rowOf(n.replace(".", "\\.")).getAttribute("aria-selected") === "true");
const press = (key: string, more = {}) => fireEvent.keyDown(document.body, { key, ...more });
const ready = () => screen.findByText("a.txt");

it("gõ chữ thì nhảy tới tên bắt đầu bằng chữ đó, gõ lại cùng chữ thì sang mục kế", async () => {
  start();
  await ready();
  press("b");
  await waitFor(() => expect(chosen()).toEqual(["b.txt"]));
  press("b");
  await waitFor(() => expect(chosen()).toEqual(["bc.txt"]));
});

it("Ctrl mũi tên chỉ đưa con trỏ, Ctrl Space bật tắt mục dưới con trỏ", async () => {
  start();
  await ready();
  fireEvent.click(rowOf("a\\.txt"));
  press("ArrowDown", { ctrlKey: true });
  press("ArrowDown", { ctrlKey: true });
  expect(chosen()).toEqual(["a.txt"]);
  press(" ", { ctrlKey: true });
  expect(chosen()).toEqual(["a.txt", "bc.txt"]);
  press(" ", { ctrlKey: true });
  expect(chosen()).toEqual(["a.txt"]);
});

it("menu Chọn: đảo lựa chọn, chọn tất cả, bỏ chọn; dòng dưới cùng ghi tổng dung lượng", async () => {
  start();
  await ready();
  const choose = (name: string) => {
    fireEvent.click(screen.getByRole("button", { name: "Chọn" }));
    fireEvent.click(screen.getByRole("menuitem", { name }));
  };
  fireEvent.click(rowOf("a\\.txt"));
  choose("Đảo lựa chọn");
  await waitFor(() => expect(chosen()).toEqual(["b.txt", "bc.txt", "d.txt"]));
  expect(await screen.findByText(/đã chọn 3 · 30 B/)).toBeTruthy();
  choose("Chọn tất cả");
  await waitFor(() => expect(chosen()).toEqual(NAMES));
  choose("Bỏ chọn");
  expect(chosen()).toEqual([]);
});

it("kéo khung từ chỗ trống chọn các dòng nằm trong khung; bấm chỗ trống thì bỏ chọn", async () => {
  start();
  await ready();
  const blank = screen.getByRole("grid").querySelector(".scroller")!;
  fireEvent.mouseDown(blank, { button: 0, clientX: 500, clientY: 130 });
  fireEvent.mouseMove(window, { clientX: 100, clientY: 40 });
  await waitFor(() => expect(chosen()).toEqual(["b.txt", "bc.txt", "d.txt"]));
  expect(blank.querySelector(".band")).not.toBeNull();
  fireEvent.mouseUp(window);
  expect(blank.querySelector(".band")).toBeNull();
  fireEvent.mouseDown(blank, { button: 0, clientX: 500, clientY: 400 });
  fireEvent.mouseUp(window);
  expect(chosen()).toEqual([]);
});

it("bật ô đánh dấu trong Cài đặt thì bấm ô không làm mất lựa chọn cũ", async () => {
  localStorage.setItem("sfe.prefs", JSON.stringify({ checkboxes: true }));
  start();
  await ready();
  const box = (name: string) => screen.getByRole("checkbox", { name: `Chọn ${name}` });
  fireEvent.click(box("a.txt"));
  fireEvent.click(box("d.txt"));
  expect(chosen()).toEqual(["a.txt", "d.txt"]);
  fireEvent.click(box("a.txt"));
  expect(chosen()).toEqual(["d.txt"]);
  fireEvent.click(screen.getByRole("checkbox", { name: "Chọn tất cả" }));
  await waitFor(() => expect(chosen()).toEqual(NAMES));
});
