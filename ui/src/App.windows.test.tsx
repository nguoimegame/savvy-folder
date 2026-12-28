import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

const rowOf = (name: string) => screen.getByRole("row", { name: new RegExp(`(^| )${name}`) });

it("chọn file thì có Chia sẻ, Mở bằng và Gửi đến", async () => {
  const ipc = fakeIpc(["a.txt"]);
  ipc.sendTargets = async () => ["Mail Recipient.MAPIMail"];
  const share = vi.spyOn(ipc, "shareItems");
  const openWith = vi.spyOn(ipc, "openWith");
  const send = vi.spyOn(ipc, "sendTo");
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  await screen.findByText("a.txt");
  expect(screen.queryByRole("button", { name: "Chia sẻ" })).toBeNull();
  fireEvent.click(rowOf("a\\.txt"));
  fireEvent.click(screen.getByRole("button", { name: "Chia sẻ" }));
  expect(share).toHaveBeenCalledWith(1, [0]);
  fireEvent.click(screen.getByRole("button", { name: "Mở bằng" }));
  expect(openWith).toHaveBeenCalledWith(1, 0);
  fireEvent.click(screen.getByRole("button", { name: /^Gửi đến/ }));
  fireEvent.click(await screen.findByRole("menuitem", { name: "Mail Recipient" }));
  expect(send).toHaveBeenCalledWith(1, [0], "Mail Recipient.MAPIMail");
});

it("bấm phải ổ tháo lắp có Đẩy ổ ra, Đổi tên ổ, Format", async () => {
  const ipc = fakeIpc(["a.txt"]);
  ipc.places = async () => ({ folders: [], pinned: [], wsl: [], drives: [{ path: "E:\\", free: null, total: null, removable: true }] });
  const command = vi.spyOn(ipc, "driveCommand");
  const rename = vi.spyOn(ipc, "driveRename");
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  const drive = await screen.findByRole("button", { name: "E:" });
  fireEvent.contextMenu(drive);
  fireEvent.click(screen.getByRole("menuitem", { name: "Đẩy ổ ra" }));
  expect(command).toHaveBeenCalledWith("E:\\", "Eject");
  fireEvent.contextMenu(drive);
  fireEvent.click(screen.getByRole("menuitem", { name: "Đổi tên ổ…" }));
  const box = screen.getByRole("textbox", { name: "Tên mới" });
  fireEvent.change(box, { target: { value: "USB" } });
  fireEvent.submit(box.closest("form")!);
  expect(rename).toHaveBeenCalledWith("E:\\", "USB");
});
