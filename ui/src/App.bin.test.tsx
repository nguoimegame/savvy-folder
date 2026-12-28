import { fireEvent, render, screen, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

it("trang Thùng rác: khôi phục mục đã chọn, dọn sạch phải xác nhận", async () => {
  const ipc = fakeIpc(["a.txt"]);
  ipc.binList = async () => [{ id: "C:\\$Recycle.Bin\\s\\$R1.txt", name: "cũ.txt", from: "C:\\x", deletedMs: 0, size: 3, folder: false }];
  const restore = vi.spyOn(ipc, "binRestore");
  const empty = vi.spyOn(ipc, "binEmpty");
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  await screen.findByText("a.txt");
  fireEvent.click(screen.getByRole("button", { name: "Thùng rác" }));
  const item = await screen.findByText("cũ.txt");
  fireEvent.click(item);
  fireEvent.click(screen.getByRole("button", { name: "Khôi phục" }));
  expect(restore).toHaveBeenCalledWith(["C:\\$Recycle.Bin\\s\\$R1.txt"]);
  fireEvent.click(await screen.findByRole("button", { name: "Dọn sạch Thùng rác" }));
  expect(empty).not.toHaveBeenCalled();
  fireEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Dọn sạch" }));
  expect(empty).toHaveBeenCalledOnce();
});
