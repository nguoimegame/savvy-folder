import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";
import type { Named } from "./ipc";

afterEach(() => localStorage.clear());

function start(path = "C:\\x\\y", names = ["a.txt", "go.lnk"]) {
  const ipc = fakeIpc(names);
  const opened: string[] = [];
  const openDir = ipc.openDir;
  ipc.openDir = (p, v, on) => (opened.push(p), openDir(p, v, on));
  render(<App ipc={ipc} initialPath={path} />);
  return { ipc, opened, last: () => opened[opened.length - 1] };
}
const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });
const box = () => screen.getByRole<HTMLInputElement>("textbox", { name: "Đường dẫn" });
const edit = () => fireEvent.keyDown(document.body, { key: "l", ctrlKey: true });
const type = (value: string) => fireEvent.change(box(), { target: { value } });
const press = (key: string) => fireEvent.keyDown(box(), { key });
const submit = () => fireEvent.submit(box().closest("form")!);
const options = () => screen.queryAllByRole("option").map((o) => o.textContent);
const openLink = async () => {
  const name = await screen.findByText("go.lnk");
  fireEvent.click(name);
  fireEvent.doubleClick(name);
};
const named = (...names: string[]): Named[] => names.map((name) => ({ name, path: `C:\\${name}` }));

it("gợi ý thư mục con, Tab điền, mũi tên rồi Enter thì đi", async () => {
  const { ipc, last } = start();
  await screen.findByText("a.txt");
  ipc.suggest = vi.fn(async () => named("Users", "Uploads"));
  edit();
  type("C:\\U");
  await waitFor(() => expect(options()).toEqual(["Users", "Uploads"]));
  press("Tab");
  expect(box().value).toBe("C:\\Users\\");
  type("C:\\U");
  press("ArrowDown");
  press("ArrowDown");
  submit();
  expect(last()).toBe("C:\\Uploads");
});

it("câu trả lời về muộn của chữ cũ không đè chữ mới", async () => {
  const { ipc } = start();
  await screen.findByText("a.txt");
  let late!: (found: Named[]) => void;
  ipc.suggest = vi.fn((text) => (text === "C:\\a" ? new Promise<Named[]>((r) => (late = r)) : Promise.resolve(named("moi"))));
  edit();
  type("C:\\a");
  type("C:\\ab");
  await waitFor(() => expect(options()).toEqual(["moi"]));
  await act(async () => late(named("cu")));
  expect(options()).toEqual(["moi"]);
});

it("nhớ địa chỉ đã gõ, trừ chỗ không có", async () => {
  const { ipc, last } = start();
  await screen.findByText("a.txt");
  ipc.missingDirs = async (paths) => paths.filter((p) => p === "D:\\sai");
  for (const path of ["D:\\z", "D:\\sai"]) {
    edit();
    type(path);
    await act(async () => void submit());
  }
  edit();
  expect(options()).toEqual(["D:\\z"]);
  press("ArrowDown");
  submit();
  expect(last()).toBe("D:\\z");
});

it("%BIẾN% và shell: được đổi trước khi đi; lỗi thì báo", async () => {
  const { ipc, last } = start();
  await screen.findByText("a.txt");
  ipc.resolveAddress = vi.fn(async (text) => {
    if (text !== "%X%") throw { code: "unsupported", message: "Chỗ này chưa xem được trong app." };
    return "C:\\that";
  });
  edit();
  type("%X%");
  submit();
  await waitFor(() => expect(last()).toBe("C:\\that"));
  edit();
  type("shell:RecycleBinFolder");
  submit();
  await screen.findByText("Chỗ này chưa xem được trong app.");
  expect(last()).toBe("C:\\that");
});

it("dấu › xổ thư mục con của cấp bên trái", async () => {
  const { ipc, last } = start();
  await screen.findByText("a.txt");
  ipc.subfolders = vi.fn(async () => [{ name: "y", path: "C:\\x\\y" }, ...named("khac")]);
  fireEvent.click(button("Thư mục con của x"));
  expect((await screen.findByRole("menuitem", { name: "y" })).querySelector("svg")).not.toBeNull();
  expect(ipc.subfolders).toHaveBeenCalledWith("C:\\x", false);
  fireEvent.click(screen.getByRole("menuitem", { name: "khac" }));
  expect(last()).toBe("C:\\khac");
});

it("chuột phải vào Quay lại thì nhảy thẳng nhiều bước", async () => {
  const { last } = start("C:\\x\\y\\z");
  await screen.findByText("a.txt");
  fireEvent.click(button("Lên thư mục cha"));
  fireEvent.click(button("Lên thư mục cha"));
  fireEvent.contextMenu(button("Quay lại"));
  expect(screen.getAllByRole("menuitem").map((m) => m.textContent)).toEqual(["y", "z"]);
  fireEvent.click(screen.getByRole("menuitem", { name: "z" }));
  expect(last()).toBe("C:\\x\\y\\z");
  fireEvent.contextMenu(button("Tiến tới"));
  expect(screen.getAllByRole("menuitem").map((m) => m.textContent)).toEqual(["y", "x"]);
});

it("nút chuột 4 và 5 là Quay lại, Tiến tới", async () => {
  const { last } = start();
  await screen.findByText("a.txt");
  fireEvent.click(button("Lên thư mục cha"));
  fireEvent.mouseUp(document.body, { button: 3 });
  expect(last()).toBe("C:\\x\\y");
  fireEvent.mouseUp(document.body, { button: 4 });
  expect(last()).toBe("C:\\x");
  fireEvent.click(button("Cài đặt"));
  fireEvent.mouseUp(document.body, { button: 3 });
  expect(last()).toBe("C:\\x");
});

it("lối tắt thư mục mở trong app, lối tắt khác mở như cũ", async () => {
  const { ipc, last } = start();
  ipc.openItem = vi.fn(async () => {});
  ipc.linkFolder = vi.fn(async () => "D:\\dich");
  await openLink();
  await waitFor(() => expect(last()).toBe("D:\\dich"));
  expect(ipc.openItem).not.toHaveBeenCalled();
  ipc.linkFolder = vi.fn(async () => null);
  await openLink();
  await waitFor(() => expect(ipc.openItem).toHaveBeenCalled());
});
