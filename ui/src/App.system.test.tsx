import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

it("Mạng: vào thư mục ảo, chép về Tải xuống; ổ đĩa thì sang Danh sách", async () => {
  const ipc = fakeIpc(["a.txt"]);
  const list = vi.fn(async (place: string) =>
    place === "network"
      ? [{ name: "Điện thoại", parsing: "::{phone}", folder: true }, { name: "Ổ D", parsing: "D:\\", folder: true }]
      : [{ name: "anh.jpg", parsing: "::{phone}\\anh", folder: false }],
  );
  ipc.shellList = list;
  const copy = vi.spyOn(ipc, "shellCopyToDownloads");
  ipc.openDir = vi.fn(ipc.openDir);
  render(<App ipc={ipc} initialPath="sfe:net" />);
  fireEvent.doubleClick(await screen.findByText("Điện thoại"));
  fireEvent.click(await screen.findByText("anh.jpg"));
  fireEvent.click(screen.getByRole("button", { name: "Chép vào Tải xuống" }));
  expect(copy).toHaveBeenCalledWith(["::{phone}\\anh"]);
  fireEvent.click(screen.getByRole("button", { name: "Lên một cấp" }));
  fireEvent.doubleClick(await screen.findByText("Ổ D"));
  expect(ipc.openDir).toHaveBeenLastCalledWith("D:\\", expect.anything(), expect.anything());
});

it("Mạng: gắn ổ mạng và gõ địa chỉ FTP", async () => {
  const ipc = fakeIpc(["a.txt"]);
  const list = vi.fn(async () => []);
  ipc.shellList = list;
  const map = vi.spyOn(ipc, "mapDrive");
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  await screen.findByText("a.txt");
  fireEvent.click(screen.getByRole("button", { name: "Mạng" }));
  fireEvent.click(await screen.findByRole("button", { name: "Gắn ổ mạng…" }));
  expect(map).toHaveBeenCalledWith(true);
  const box = screen.getByRole("textbox", { name: "Địa chỉ FTP, SFTP hoặc máy" });
  fireEvent.change(box, { target: { value: "ftp://may" } });
  fireEvent.submit(box.closest("form")!);
  expect(list).toHaveBeenLastCalledWith("ftp://may");
});

it("Mạng: dán file đã sao chép vào máy chủ FTP đang mở", async () => {
  const ipc = fakeIpc(["a.txt"]);
  const paste = vi.spyOn(ipc, "shellPaste");
  render(<App ipc={ipc} initialPath="sfe:net" />);
  const button = await screen.findByRole("button", { name: "Dán vào đây" });
  expect(button).toHaveProperty("disabled", true);
  const box = screen.getByRole("textbox", { name: "Địa chỉ FTP, SFTP hoặc máy" });
  fireEvent.change(box, { target: { value: "ftp://may" } });
  fireEvent.submit(box.closest("form")!);
  await vi.waitFor(() => expect(button).toHaveProperty("disabled", false));
  fireEvent.click(button);
  expect(paste).toHaveBeenCalledWith("ftp://may");
  await screen.findByText("Đã gửi 1 file lên máy chủ");
});

it("Thiết bị đang cắm hiện ở cột trái, mở được và dán vào được", async () => {
  const ipc = fakeIpc(["a.txt"]);
  ipc.devices = async () => [{ name: "Điện thoại của tôi", parsing: "::{pc}\\\\?\\usb#1", folder: true }];
  const list = vi.fn(async () => [{ name: "DCIM", parsing: "::{pc}\\dcim", folder: true }]);
  ipc.shellList = list;
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  fireEvent.click(await screen.findByRole("button", { name: "Điện thoại của tôi" }));
  await screen.findByText("DCIM");
  expect(list).toHaveBeenLastCalledWith("::{pc}\\\\?\\usb#1");
  expect(screen.getByRole("button", { name: "Dán vào đây" })).toHaveProperty("disabled", false);
  expect(screen.queryByRole("button", { name: "Gắn ổ mạng…" })).toBeNull();
});

it("Mạng: gõ địa chỉ SFTP, bấm đúp file thì chép về Tải xuống", async () => {
  const ipc = fakeIpc(["a.txt"]);
  ipc.shellList = vi.fn(async (place: string) => (place === "network" ? [] : [{ name: "log.txt", parsing: `${place}/log.txt`, folder: false }]));
  const copy = vi.spyOn(ipc, "shellCopyToDownloads");
  render(<App ipc={ipc} initialPath="sfe:net" />);
  const box = await screen.findByRole("textbox", { name: "Địa chỉ FTP, SFTP hoặc máy" });
  fireEvent.change(box, { target: { value: "sftp://an@may/srv" } });
  fireEvent.submit(box.closest("form")!);
  fireEvent.doubleClick(await screen.findByText("log.txt"));
  expect(copy).toHaveBeenCalledWith(["sftp://an@may/srv/log.txt"]);
});
