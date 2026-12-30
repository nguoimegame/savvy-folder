import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { App } from "./App";
import type { NewVersion } from "./ipc";
import { fakeIpc } from "./listing/fakeIpc";

const DAY = 86_400_000;
const banner = () => screen.queryByRole("region", { name: "Báo khi có bản mới" });

function setup(answer: () => Promise<NewVersion | null>) {
  const ipc = fakeIpc(["a.txt"]);
  ipc.newerVersion = vi.fn(answer);
  ipc.openHomePage = vi.fn(async () => {});
  const app = render(<App ipc={ipc} initialPath={"C:\\x"} />);
  return { ipc, app };
}
async function turnOn() {
  await screen.findByText("a.txt");
  fireEvent.click(screen.getByRole("button", { name: "Cài đặt" }));
  fireEvent.click(screen.getByRole("tab", { name: "Hệ thống" }));
  fireEvent.click(screen.getByRole("checkbox", { name: "Báo khi có bản mới" }));
}

afterEach(() => {
  vi.restoreAllMocks();
  localStorage.clear();
});

it("mặc định tắt: không hỏi gì ra mạng", async () => {
  const { ipc } = setup(async () => ({ version: "9.9.9", canInstall: false }));
  await screen.findByText("a.txt");
  expect(ipc.newerVersion).not.toHaveBeenCalled();
});

it("bật thì hỏi, có bản mới thì báo và mở được trang; tắt thì lời báo mất", async () => {
  const { ipc } = setup(async () => ({ version: "9.9.9", canInstall: false }));
  await turnOn();
  await screen.findByText("Đã có SavvyFolder 9.9.9.");
  // A copy that did not come from the installer cannot update itself.
  expect(screen.queryByRole("button", { name: "Cập nhật" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "savvyfolder.com" }));
  expect(ipc.openHomePage).toHaveBeenCalledTimes(1);
  fireEvent.click(screen.getByRole("checkbox", { name: "Báo khi có bản mới" }));
  expect(banner()).toBeNull();
});

it("mỗi ngày một lần; hỏi không được thì lần mở sau hỏi lại", async () => {
  const now = vi.spyOn(Date, "now").mockReturnValue(1000 * DAY);
  localStorage.setItem("sfe.prefs", JSON.stringify({ updates: true }));
  const open = async (answer: () => Promise<NewVersion | null>, asks: number) => {
    const { ipc, app } = setup(answer);
    await screen.findByText("a.txt");
    await waitFor(() => expect(ipc.newerVersion).toHaveBeenCalledTimes(asks));
    expect(banner()).toBeNull();
    app.unmount();
  };
  await open(async () => Promise.reject({ message: "mất mạng" }), 1);
  await open(async () => null, 1);
  await open(async () => null, 0);
  now.mockReturnValue(1001 * DAY);
  await open(async () => null, 1);
});

it("bấm Cập nhật thì cài luôn; hỏng thì nói lý do và bấm lại được", async () => {
  const { ipc } = setup(async () => ({ version: "9.9.9", canInstall: true }));
  const why = "File tải về không khớp mã SHA-256 nên đã bị xóa.";
  ipc.installUpdate = vi.fn().mockRejectedValueOnce({ code: "invalid", message: why }).mockReturnValue(new Promise(() => {}));
  await turnOn();
  const button = await screen.findByRole("button", { name: "Cập nhật" });
  expect(ipc.installUpdate).not.toHaveBeenCalled();
  fireEvent.click(button);
  expect((await screen.findByRole("alert")).textContent).toBe(why);
  fireEvent.click(button);
  expect(ipc.installUpdate).toHaveBeenCalledTimes(2);
  expect(screen.queryByRole("alert")).toBeNull();
  expect(button).toHaveProperty("disabled", true);
  expect(banner()!.textContent).toContain("Đang tải…");
});
