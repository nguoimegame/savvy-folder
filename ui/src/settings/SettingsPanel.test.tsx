import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "../App";
import { fakeIpc } from "../listing/fakeIpc";
import { SettingsPanel } from "./SettingsPanel";

const page = (name: string | RegExp) => fireEvent.click(screen.getByRole("tab", { name }));

function setup() {
  const ipc = fakeIpc([]);
  render(<SettingsPanel ipc={ipc} open currentFolder="C:\Ảnh" onClose={() => {}} />);
  page("AI");
  return ipc;
}
const toggle = () => screen.findByRole<HTMLInputElement>("checkbox");

it("quyền cho AI mặc định tắt và nói rõ dữ liệu đi đâu", async () => {
  setup();
  expect((await toggle()).checked).toBe(false);
  expect(screen.getByText(/nội dung file nó đọc sẽ rời khỏi máy này/)).toBeTruthy();
  expect(screen.queryByText("Chọn ít nhất một thư mục.")).toBeNull();
});

it("bật mà chưa có thư mục thì nhắc", async () => {
  const ipc = setup();
  fireEvent.click(await toggle());
  expect(await screen.findByText("Chọn ít nhất một thư mục.")).toBeTruthy();
  expect(ipc.ai.enabled).toBe(true);
});

it("thêm thư mục đang mở hoặc gõ tay, rồi bỏ đi", async () => {
  const ipc = setup();
  fireEvent.click(await screen.findByRole("button", { name: "Thêm thư mục đang mở" }));
  expect(await screen.findByText("C:\\Ảnh")).toBeTruthy();
  fireEvent.change(screen.getByRole("textbox", { name: "Thư mục khác" }), { target: { value: " D:\\Tài liệu " } });
  fireEvent.click(screen.getByRole("button", { name: "Thêm" }));
  expect(await screen.findByText("D:\\Tài liệu")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Bỏ C:\\Ảnh" }));
  await waitFor(() => expect(ipc.ai.roots).toEqual(["D:\\Tài liệu"]));
  expect(screen.queryByText("C:\\Ảnh")).toBeNull();
});

it("hiện lỗi khi thư mục không thêm được", async () => {
  const ipc = setup();
  ipc.addAiRoot = async () => Promise.reject({ code: "notFound", message: "Không tìm thấy thư mục này." });
  fireEvent.click(await screen.findByRole("button", { name: "Thêm thư mục đang mở" }));
  expect(await screen.findByText("Không tìm thấy thư mục này.")).toBeTruthy();
});

it("chép cấu hình MCP", async () => {
  const writeText = vi.fn(async (_text: string) => {});
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
  setup();
  fireEvent.click(await screen.findByRole("button", { name: "Chép cấu hình MCP" }));
  expect(await screen.findByText("Đã chép.")).toBeTruthy();
  expect(JSON.parse(writeText.mock.calls[0][0])).toEqual({
    mcpServers: { "smart-file-explorer": { command: "C:\\app\\sfe.exe", args: ["mcp"] } },
  });
});

it("nút Cài đặt trên thanh công cụ mở và đóng bảng", async () => {
  render(<App ipc={fakeIpc([])} initialPath="C:\x" />);
  expect(screen.queryByRole("dialog", { name: "Cài đặt" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Cài đặt" }));
  expect(screen.getByRole("dialog", { name: "Cài đặt" })).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Đóng" }));
  expect(screen.queryByRole("dialog", { name: "Cài đặt" })).toBeNull();
});

it("chép không được thì báo và đưa cấu hình ra để chép tay", async () => {
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: async () => Promise.reject(new Error("x")) } });
  setup();
  fireEvent.click(await screen.findByRole("button", { name: "Chép cấu hình MCP" }));
  expect(await screen.findByText("Không chép được. Hãy chọn và chép đoạn dưới đây.")).toBeTruthy();
  expect(screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Cấu hình MCP" }).value).toContain('"smart-file-explorer"');
});

it("nói rõ trình xem nào không nạp được và bản cài đặt hỏng nằm đâu", async () => {
  const ipc = fakeIpc([]);
  ipc.ai.broken = "C:\\data\\settings.broken.json";
  ipc.extensionProblems = async () => [{ file: "C:\\data\\extensions\\csv", issues: [{ path: "entry", message: "Không có file này." }] }];
  render(<SettingsPanel ipc={ipc} open currentFolder="C:\x" onClose={() => {}} />);
  fireEvent.click(await screen.findByRole("tab", { name: "Hệ thống, có lỗi cần xem" }));
  expect(await screen.findByText("1 trình xem lỗi")).toBeTruthy();
  expect(screen.getByText("C:\\data\\extensions\\csv: entry Không có file này.")).toBeTruthy();
  expect(await screen.findByText(/C:\\data\\settings\.broken\.json/)).toBeTruthy();
});

it("mỗi lúc hiện một mục, đổi được bằng phím mũi tên", async () => {
  render(<App ipc={fakeIpc([])} initialPath="C:\x" />);
  const button = screen.getByRole("button", { name: "Cài đặt" });
  button.focus();
  fireEvent.click(button);
  const first = screen.getByRole("tab", { name: "Giao diện" });
  expect(document.activeElement).toBe(first);
  expect(screen.getByRole("tabpanel", { name: "Giao diện" })).toBeTruthy();
  fireEvent.keyDown(first, { key: "ArrowDown" });
  expect(document.activeElement).toBe(screen.getByRole("tab", { name: "Hiển thị" }));
  expect(screen.getAllByRole("tabpanel")).toHaveLength(1);
  expect(screen.getByRole("checkbox", { name: "Ẩn đuôi file" })).toBeTruthy();
  fireEvent.keyDown(document.activeElement!, { key: "Escape" });
  expect(document.activeElement).toBe(button);
});

it("Tab không ra khỏi hộp thoại; bấm ra ngoài thì đóng", async () => {
  const onClose = vi.fn();
  render(<SettingsPanel ipc={fakeIpc([])} open currentFolder="C:\x" onClose={onClose} />);
  page("AI");
  const last = await screen.findByRole("button", { name: "Chép cấu hình MCP" });
  last.focus();
  fireEvent.keyDown(last, { key: "Tab" });
  expect(document.activeElement).toBe(screen.getByRole("tab", { name: "AI" }));
  fireEvent.keyDown(document.activeElement!, { key: "Tab", shiftKey: true });
  expect(document.activeElement).toBe(last);
  const dialog = screen.getByRole("dialog");
  fireEvent.mouseDown(dialog);
  expect(onClose).not.toHaveBeenCalled();
  fireEvent.mouseDown(dialog.parentElement!);
  expect(onClose).toHaveBeenCalledOnce();
});
