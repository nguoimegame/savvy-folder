import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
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
async function openSwitch() {
  await screen.findByText("a.txt");
  fireEvent.click(screen.getByRole("button", { name: "Cài đặt" }));
  fireEvent.click(screen.getByRole("tab", { name: "Hệ thống" }));
  return screen.getByRole("checkbox", { name: "Báo khi có bản mới" });
}

afterEach(() => {
  vi.restoreAllMocks();
  localStorage.clear();
});

it("đã tắt thì không hỏi gì ra mạng", async () => {
  localStorage.setItem("sfe.prefs", JSON.stringify({ updates: false }));
  const { ipc } = setup(async () => ({ version: "9.9.9", canInstall: false }));
  await screen.findByText("a.txt");
  expect(ipc.newerVersion).not.toHaveBeenCalled();
});

it("mặc định bật: có bản mới thì báo và mở được trang; tắt thì lời báo mất", async () => {
  const { ipc } = setup(async () => ({ version: "9.9.9", canInstall: false }));
  const toggle = await openSwitch();
  expect(toggle).toHaveProperty("checked", true);
  await screen.findByText("Đã có SavvyFolder 9.9.9.");
  // A copy that did not come from the installer cannot update itself.
  expect(screen.queryByRole("button", { name: "Cập nhật" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "savvyfolder.com" }));
  expect(ipc.openHomePage).toHaveBeenCalledTimes(1);
  fireEvent.click(toggle);
  expect(banner()).toBeNull();
});

it("mỗi ngày một lần; hỏi không được thì lần mở sau hỏi lại", async () => {
  const now = vi.spyOn(Date, "now").mockReturnValue(1000 * DAY);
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

it("đang mở trang web thì hỏi trước khi cập nhật", async () => {
  const { ipc } = setup(async () => ({ version: "9.9.9", canInstall: true }));
  const why = "Cập nhật sẽ đóng các trang Google Drive và OneDrive đang mở. File đang tải lên sẽ bị dừng.";
  ipc.installUpdate = vi.fn(async (closePages: boolean) => (closePages ? new Promise<void>(() => {}) : Promise.reject({ code: "pagesOpen", message: why })));
  fireEvent.click(await screen.findByRole("button", { name: "Cập nhật" }));
  const dialog = await screen.findByRole("dialog", { name: "Cập nhật" });
  expect(dialog.textContent).toContain(why);
  fireEvent.click(within(dialog).getByRole("button", { name: "Hủy" }));
  expect(ipc.installUpdate).toHaveBeenCalledTimes(1);
  fireEvent.click(screen.getByRole("button", { name: "Cập nhật" }));
  fireEvent.click(within(await screen.findByRole("dialog")).getByRole("button", { name: "Cập nhật" }));
  await waitFor(() => expect(ipc.installUpdate).toHaveBeenLastCalledWith(true));
  expect(screen.queryByRole("dialog")).toBeNull();
});

/** `installUpdate` that waits until cancelled. */
function pending(ipc: ReturnType<typeof fakeIpc>) {
  ipc.installUpdate = vi.fn(() => new Promise<void>((_, reject) => {
    ipc.cancelUpdate = vi.fn(async () => reject({ code: "io", message: "Đã hủy." }));
  }));
}

it("đang tải thì hủy được, và tắt cài đặt cũng hủy", async () => {
  const { ipc } = setup(async () => ({ version: "9.9.9", canInstall: true }));
  pending(ipc);
  fireEvent.click(await screen.findByRole("button", { name: "Cập nhật" }));
  fireEvent.click(screen.getByRole("button", { name: "Hủy" }));
  expect((await screen.findByRole("alert")).textContent).toBe("Đã hủy.");
  fireEvent.click(screen.getByRole("button", { name: "Cập nhật" }));
  fireEvent.click(await openSwitch());
  await waitFor(() => expect(ipc.cancelUpdate).toHaveBeenCalledTimes(1));
});

it("cửa sổ mở bằng --open gửi thẻ sang bản mới, hủy thì trả lại danh sách cũ", async () => {
  const old = { active: 0, tabs: [{ path: "C:\\cũ", key: "name", desc: false, showHidden: false }] };
  localStorage.setItem("sfe.tabs", JSON.stringify(old));
  const { ipc } = setup(async () => ({ version: "9.9.9", canInstall: true }));
  pending(ipc);
  const stored = () => JSON.parse(localStorage.getItem("sfe.tabs")!);
  fireEvent.click(await screen.findByRole("button", { name: "Cập nhật" }));
  await waitFor(() => expect(stored().tabs.map((t: { path: string }) => t.path)).toEqual(["C:\\cũ", "C:\\x"]));
  expect(stored().active).toBe(1);
  fireEvent.click(screen.getByRole("button", { name: "Hủy" }));
  await waitFor(() => expect(stored()).toEqual(old));
});
