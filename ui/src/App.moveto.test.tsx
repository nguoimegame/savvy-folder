import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

it("menu chuột phải đề xuất nơi hay chuyển tới", async () => {
  const ipc = fakeIpc(["a.pdf"]);
  ipc.moveTargets = vi.fn(async () => ["D:\\Hóa đơn"]);
  ipc.moveTo = vi.fn(async () => ({ message: "Đã chuyển 1 mục", names: [], undoable: true }));
  render(<App ipc={ipc} initialPath="C:\x" />);
  fireEvent.contextMenu(await screen.findByText("a.pdf"));
  fireEvent.click(await screen.findByRole("menuitem", { name: "Chuyển đến" }));
  fireEvent.click(await screen.findByRole("menuitem", { name: "D:\\Hóa đơn" }));
  await waitFor(() => expect(ipc.moveTo).toHaveBeenCalledWith(1, [expect.any(Number)], "D:\\Hóa đơn"));
});
