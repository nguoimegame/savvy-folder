import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";
import { clearThumbs } from "./listing/thumbs";

afterEach(() => (localStorage.clear(), clearThumbs()));

function start(names = ["a.txt", "b.txt", "anh.jpg"]) {
  const ipc = fakeIpc(names);
  ipc.thumbnail = vi.fn(async () => "data:image/png;base64,AAAA");
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  return { ipc };
}
const choose = (name: string) => {
  fireEvent.click(screen.getByRole("button", { name: "Kiểu xem" }));
  fireEvent.click(screen.getByRole("menuitem", { name }));
};
const table = () => screen.getByRole("grid");
const rowOf = (name: string) => screen.getByRole("row", { name: new RegExp(`^${name}`) });
const press = (key: string, more = {}) => fireEvent.keyDown(document.body, { key, ...more });

it("đổi kiểu xem từ menu và bằng Ctrl Shift số", async () => {
  start();
  await screen.findByText("a.txt");
  expect(table().dataset.layout).toBe("details");
  expect(screen.getByRole("columnheader", { name: /^Tên/ })).toBeTruthy();
  choose("Icon lớn");
  expect(table().dataset.layout).toBe("large");
  expect(screen.queryByRole("columnheader")).toBeNull();
  press("!", { ctrlKey: true, shiftKey: true, code: "Digit6" });
  expect(table().dataset.layout).toBe("details");
});

it("trong lưới thì mũi tên trái phải sang ô bên, lên xuống nhảy một hàng", async () => {
  start(Array.from({ length: 30 }, (_, i) => `f${String(i).padStart(2, "0")}.txt`));
  await screen.findByText("f00.txt");
  choose("Icon vừa");
  fireEvent.click(rowOf("f00"));
  press("ArrowRight");
  await waitFor(() => expect(rowOf("f01").getAttribute("aria-selected")).toBe("true"));
  // Table is 1000 px wide, cells 112 px: 8 columns.
  press("ArrowDown");
  await waitFor(() => expect(rowOf("f09").getAttribute("aria-selected")).toBe("true"));
});

it("kiểu lớn vẽ nội dung ảnh, chi tiết chỉ xin icon", async () => {
  const { ipc } = start();
  await screen.findByText("anh.jpg");
  await waitFor(() => expect(ipc.thumbnail).toHaveBeenCalledWith(1, 2, 16, true));
  choose("Icon lớn");
  await waitFor(() => expect(ipc.thumbnail).toHaveBeenCalledWith(1, 2, 96, false));
  await waitFor(() => expect(rowOf("anh").querySelector("img")).not.toBeNull());
});

it("mỗi loại file chỉ xin icon một lần", async () => {
  const { ipc } = start(["a.txt", "b.txt"]);
  await screen.findByText("a.txt");
  await waitFor(() => expect(rowOf("b").querySelector("img")).not.toBeNull());
  expect(ipc.thumbnail).toHaveBeenCalledTimes(1);
});

it("xin vài ảnh cùng lúc, nên một ảnh chậm không giữ các ảnh khác", async () => {
  const { ipc } = start(["a.jpg", "b.jpg", "c.jpg", "d.jpg", "e.jpg", "f.jpg"]);
  await screen.findByText("a.jpg");
  await waitFor(() => expect(rowOf("f").querySelector("img")).not.toBeNull());
  const asked: number[] = [];
  let finish = () => {};
  ipc.thumbnail = (_session, id) => {
    asked.push(id);
    return new Promise((done) => (finish = () => done("data:image/png;base64,BBBB")));
  };
  choose("Icon lớn");
  await waitFor(() => expect(asked).toHaveLength(4));
  finish();
  await waitFor(() => expect(asked).toHaveLength(5));
  expect(new Set(asked).size).toBe(5);
});

it("sắp xếp được từ menu kiểu xem khi không có tiêu đề cột", async () => {
  const { ipc } = start();
  const views: string[] = [];
  const setView = ipc.setView;
  ipc.setView = (s, v) => (views.push(v.key), setView(s, v));
  await screen.findByText("a.txt");
  choose("Ô");
  choose("Sắp theo Dung lượng");
  await waitFor(() => expect(views.at(-1)).toBe("size"));
});
