import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

const DAY = 86_400_000;
const banner = () => screen.queryByRole("region", { name: "Đặt làm mặc định" });

function setup(isDefault: () => Promise<boolean>) {
  const ipc = fakeIpc(["a.txt"]);
  ipc.isDefaultExplorer = vi.fn(isDefault);
  const set = vi.spyOn(ipc, "setDefaultExplorer");
  const app = render(<App ipc={ipc} initialPath={"C:\\x"} />);
  return { ipc, set, app };
}
const click = async (name: string) => fireEvent.click(await screen.findByRole("button", { name }));

afterEach(() => {
  vi.restoreAllMocks();
  localStorage.clear();
});

it("chưa là mặc định thì nhắc, đặt xong thì chỉ cách trả lại", async () => {
  const { set } = setup(async () => false);
  await screen.findByText(/chưa phải trình duyệt file mặc định/);
  expect(set).not.toHaveBeenCalled();
  await click("Đặt làm mặc định");
  expect(await screen.findByText(/Nhấn Win E để thử/)).toBeTruthy();
  expect(set).toHaveBeenCalledWith(true);
  // The Settings panel updates too.
  expect(screen.getByText("Trả lại cho File Explorer")).toBeTruthy();
  await click("Đóng thông báo");
  expect(banner()).toBeNull();
});

it.each([
  ["đã là mặc định", async () => true],
  ["không đọc được", async () => Promise.reject({ message: "hỏng" })],
])("%s thì không nhắc", async (_name, isDefault) => {
  const { ipc } = setup(isDefault);
  await screen.findByText("a.txt");
  await waitFor(() => expect(ipc.isDefaultExplorer).toHaveBeenCalled());
  expect(banner()).toBeNull();
});

it("không ghi được thì báo lỗi và giữ nút để thử lại", async () => {
  const { set } = setup(async () => false);
  set.mockRejectedValueOnce({ message: "Không ghi được vào registry." });
  await click("Đặt làm mặc định");
  expect((await screen.findByRole("alert")).textContent).toBe("Không ghi được vào registry.");
  await click("Đặt làm mặc định");
  expect(await screen.findByText(/Nhấn Win E để thử/)).toBeTruthy();
});

it("Để sau: im 7 ngày rồi nhắc lại", async () => {
  const now = vi.spyOn(Date, "now").mockReturnValue(1000 * DAY);
  let { app } = setup(async () => false);
  await click("Để sau");
  expect(banner()).toBeNull();
  for (const [days, shown] of [[6, false], [8, true]] as const) {
    now.mockReturnValue((1000 + days) * DAY);
    app.unmount();
    ({ app } = setup(async () => false));
    await screen.findByText("a.txt");
    if (shown) await waitFor(() => expect(banner()).toBeTruthy());
    else expect(banner()).toBeNull();
  }
});

it("Không nhắc lại: không bao giờ hiện nữa", async () => {
  const { app } = setup(async () => false);
  await click("Không nhắc lại");
  expect(banner()).toBeNull();
  app.unmount();
  setup(async () => false);
  await screen.findByText("a.txt");
  expect(banner()).toBeNull();
});

it("đặt trong Cài đặt thì lời nhắc tự mất", async () => {
  setup(async () => false);
  await screen.findByText(/chưa phải trình duyệt file mặc định/);
  await click("Cài đặt");
  fireEvent.click(screen.getByRole("tab", { name: "Hệ thống" }));
  await click("Đặt app này làm mặc định");
  await waitFor(() => expect(banner()).toBeNull());
});
