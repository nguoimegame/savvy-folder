import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

it("Máy này: vào điện thoại, chép về Tải xuống; ổ đĩa thì sang Danh sách", async () => {
  const ipc = fakeIpc(["a.txt"]);
  const list = vi.fn(async (place: string) =>
    place === "computer"
      ? [{ name: "Điện thoại", parsing: "::{phone}", folder: true }, { name: "Ổ D", parsing: "D:\\", folder: true }]
      : [{ name: "anh.jpg", parsing: "::{phone}\\anh", folder: false }],
  );
  ipc.shellList = list;
  const copy = vi.spyOn(ipc, "shellCopyToDownloads");
  ipc.openDir = vi.fn(ipc.openDir);
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  await screen.findByText("a.txt");
  fireEvent.click(screen.getByRole("button", { name: "Máy này" }));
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
  const box = screen.getByRole("textbox", { name: "Địa chỉ FTP hoặc máy" });
  fireEvent.change(box, { target: { value: "ftp://may" } });
  fireEvent.submit(box.closest("form")!);
  expect(list).toHaveBeenLastCalledWith("ftp://may");
});
