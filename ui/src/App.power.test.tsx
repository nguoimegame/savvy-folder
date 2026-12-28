import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

beforeEach(() => localStorage.clear());

async function open(ipc = fakeIpc(["a.txt", "anh.png"])) {
  render(<App ipc={ipc} initialPath="C:\x\y" />);
  await screen.findAllByText("a.txt");
  return ipc;
}

async function command(name: string) {
  fireEvent.keyDown(document.body, { key: "p", ctrlKey: true, shiftKey: true });
  const box = await screen.findByRole("combobox");
  fireEvent.change(box, { target: { value: name } });
  fireEvent.keyDown(box, { key: "Enter" });
}

it("phím đã đổi mở bảng lệnh, phím cũ thôi tác dụng", async () => {
  localStorage.setItem("sfe.prefs", JSON.stringify({ keys: { palette: "Alt+Q" } }));
  await open();
  fireEvent.keyDown(document.body, { key: "p", ctrlKey: true, shiftKey: true });
  expect(screen.queryByRole("dialog", { name: "Bảng lệnh" })).toBeNull();
  fireEvent.keyDown(document.body, { key: "q", altKey: true });
  expect(await screen.findByRole("dialog", { name: "Bảng lệnh" })).toBeTruthy();
});

it("lệnh tự đặt chạy từ bảng lệnh, Ctrl Shift V dán vào hàng đợi", async () => {
  const ipc = fakeIpc(["a.txt"]);
  ipc.userCommands = async () => [{ name: "Mở bằng X", program: "x.exe", args: "{paths}" }];
  ipc.runUserCommand = vi.fn(async () => {});
  ipc.queuePaste = vi.fn(async () => "Đã chép 1 mục");
  await open(ipc);
  fireEvent.click(screen.getByText("a.txt"));
  await command("chay mo bang x");
  await waitFor(() => expect(ipc.runUserCommand).toHaveBeenCalledWith(expect.any(Number), [expect.any(Number)], "Mở bằng X"));
  fireEvent.keyDown(document.body, { key: "V", ctrlKey: true, shiftKey: true });
  expect(await screen.findByText("Đã chép 1 mục")).toBeTruthy();
});

it("trạng thái Git chỉ hỏi khi bật, hiện chấm và tên nhánh", async () => {
  const ipc = fakeIpc(["a.txt"]);
  ipc.gitStatus = vi.fn(async () => ({ branch: "main", entries: { "a.txt": "modified" as const } }));
  await open(ipc);
  expect(ipc.gitStatus).not.toHaveBeenCalled();
  await command("trang thai git");
  expect(await screen.findByRole("img", { name: "Git: modified" }, { timeout: 2000 })).toBeTruthy();
  expect(screen.getByText(/Git: main/)).toBeTruthy();
});

it("đổi ảnh chỉ nhận ảnh trong số mục đang chọn", async () => {
  const ipc = fakeIpc(["a.txt", "anh.png"]);
  ipc.convertImages = vi.fn(async () => "Đã tạo 1 ảnh");
  await open(ipc);
  fireEvent.click(screen.getByText("a.txt"));
  fireEvent.click(screen.getByText("anh.png"), { ctrlKey: true });
  await command("doi dinh dang");
  const dialog = await screen.findByRole("dialog", { name: "Đổi định dạng và cỡ ảnh" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Tạo ảnh" }));
  await waitFor(() => expect(ipc.convertImages).toHaveBeenCalledWith(expect.any(Number), [expect.any(Number)], "jpg", 0));
});

it("cột lồng nhau hiện thư mục cha", async () => {
  await open();
  await command("cot long nhau");
  expect(await screen.findByRole("list", { name: "Cột thư mục cha" })).toBeTruthy();
});

it("lệnh do extension đề xuất chỉ thành lệnh khi người dùng bấm Thêm", async () => {
  const ipc = fakeIpc(["a.txt"]);
  const suggested = { name: "Công cụ: Mở", program: "notepad.exe", args: "{path}" };
  ipc.extensionCommands = async () => [suggested];
  const set = vi.spyOn(ipc, "setUserCommands");
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  await screen.findByText("a.txt");
  fireEvent.click(screen.getByRole("button", { name: "Cài đặt" }));
  fireEvent.click(await screen.findByRole("tab", { name: "Lệnh tự đặt" }));
  expect(await screen.findByText(/notepad\.exe \{path\}/)).toBeTruthy();
  expect(set).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Thêm lệnh Công cụ: Mở" }));
  expect(set).toHaveBeenCalledWith([suggested]);
});
