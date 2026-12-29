import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import type { Habit } from "./ipc";
import { fakeIpc } from "./listing/fakeIpc";

const habit: Habit = { exts: ["jpg", "pdf"], dest: "D:\\Hóa đơn", files: 12, times: 4 };

async function opened() {
  const ipc = fakeIpc(["a.pdf"]);
  let left = [habit];
  ipc.ruleHabits = vi.fn(async () => left);
  ipc.acceptHabit = vi.fn(async () => void (left = []));
  ipc.declineHabit = vi.fn(async () => void (left = []));
  render(<App ipc={ipc} initialPath="C:\x" />);
  await screen.findByText("a.pdf");
  fireEvent.click(await screen.findByRole("button", { name: "Gợi ý luật" }));
  const dialog = await screen.findByRole("dialog", { name: "Gợi ý luật" });
  await within(dialog).findByText("4 đợt, 12 file JPG, PDF vào D:\\Hóa đơn");
  return { ipc, dialog };
}

it("tạo luật từ thói quen sau khi người dùng sửa và bấm", async () => {
  const { ipc, dialog } = await opened();
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Chỉ khi tên file có chữ" }), { target: { value: "hóa đơn" } });
  expect(ipc.acceptHabit).not.toHaveBeenCalled();
  fireEvent.click(within(dialog).getByRole("button", { name: "Tạo luật" }));
  await waitFor(() => expect(ipc.acceptHabit).toHaveBeenCalledWith(expect.any(Number), ["jpg", "pdf"], "D:\\Hóa đơn", "JPG, PDF → Hóa đơn", "hóa đơn"));
  expect(await within(dialog).findByText(/Đã tạo luật/)).toBeTruthy();
  await waitFor(() => expect(screen.queryByRole("button", { name: "Gợi ý luật" })).toBeNull());
});

it("từ chối thì không gợi ý nữa và không tạo luật", async () => {
  const { ipc, dialog } = await opened();
  fireEvent.click(within(dialog).getByRole("button", { name: "Đừng gợi ý nữa" }));
  await waitFor(() => expect(ipc.declineHabit).toHaveBeenCalledWith(expect.any(Number), ["jpg", "pdf"], "D:\\Hóa đơn"));
  expect(await within(dialog).findByText("Sẽ không gợi ý việc này nữa.")).toBeTruthy();
  expect(ipc.acceptHabit).not.toHaveBeenCalled();
});
