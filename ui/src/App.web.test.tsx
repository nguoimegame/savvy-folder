import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

const box = (left: number, top: number, width: number, height: number) => new DOMRect(left, top, width, height);

/** The page box is at 200,100; menus open inside it. */
function start() {
  const ipc = fakeIpc(["a.txt"]);
  const calls = { show: vi.spyOn(ipc, "webShow"), hide: vi.spyOn(ipc, "webHide"), close: vi.spyOn(ipc, "webClose"), reloaded: vi.spyOn(ipc, "webReload") };
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
    if (this.className === "web-page") return box(200, 100, 600, 400);
    return this.getAttribute("role") === "menu" ? box(150, 150, 220, 200) : box(0, 0, 0, 0);
  });
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  return calls;
}
const link = (name: string) => screen.getByRole("button", { name });

it("Web: mở trang Google Drive đúng chỗ trong khung chính", async () => {
  const { show, hide } = start();
  await screen.findByText("a.txt");
  expect(show).not.toHaveBeenCalled();
  fireEvent.click(link("Google Drive"));
  await waitFor(() => expect(show).toHaveBeenCalledWith("google", { x: 200, y: 100, width: 600, height: 400, radius: 0 }));
  expect(hide).not.toHaveBeenCalled();
});

it.each([["Dropbox", "dropbox"], ["MEGA", "mega"], ["TeraBox", "terabox"]])("Web: mở trang %s", async (name, site) => {
  const { show } = start();
  fireEvent.click(link(name));
  await waitFor(() => expect(show).toHaveBeenCalledWith(site, expect.anything()));
});

it("Web: ẩn trang khi menu đè lên, hiện lại khi đóng menu", async () => {
  const { show, hide } = start();
  fireEvent.click(link("OneDrive"));
  await waitFor(() => expect(show).toHaveBeenCalledTimes(1));
  fireEvent.contextMenu(link("Google Drive"));
  await waitFor(() => expect(hide).toHaveBeenCalledWith("onedrive"));
  fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
  await waitFor(() => expect(show).toHaveBeenCalledTimes(2));
});

it("Web: rời trang thì chỉ ẩn để không ngắt lượt tải lên; đóng tab mới đóng trang", async () => {
  const { show, hide, close } = start();
  await screen.findByText("a.txt");
  fireEvent.click(link("Tab mới"));
  fireEvent.click(await waitFor(() => link("Google Drive")));
  await waitFor(() => expect(show).toHaveBeenCalled());
  fireEvent.click(link("Mạng"));
  await waitFor(() => expect(hide).toHaveBeenCalledWith("google"));
  fireEvent.click(link("Quay lại"));
  await waitFor(() => expect(show).toHaveBeenCalledTimes(2));
  expect(close).not.toHaveBeenCalled();
  fireEvent.click(link("Đóng tab Google Drive"));
  await waitFor(() => expect(close).toHaveBeenCalledWith("google"));
});

it("Web: F5 đọc lại trang", async () => {
  const { show, reloaded } = start();
  fireEvent.click(link("Google Drive"));
  await waitFor(() => expect(show).toHaveBeenCalled());
  act(() => void fireEvent.keyDown(document.body, { key: "F5" }));
  await waitFor(() => expect(reloaded).toHaveBeenCalledWith("google"));
});

it("Web: mở lỗi thì F5 mở lại", async () => {
  const { show, reloaded } = start();
  show.mockRejectedValueOnce({ code: "io", message: "lỗi thử" });
  fireEvent.click(link("Google Drive"));
  await screen.findByText("lỗi thử");
  expect(show).toHaveBeenCalledTimes(1);
  act(() => void fireEvent.keyDown(document.body, { key: "F5" }));
  await waitFor(() => expect(show).toHaveBeenCalledTimes(2));
  expect(reloaded).not.toHaveBeenCalled();
});

it("Web: đóng tab khi trang chưa mở xong thì đóng trang sau khi mở xong", async () => {
  const { show, close } = start();
  let opened = () => {};
  show.mockImplementation(() => new Promise<void>((resolve) => (opened = resolve)));
  await screen.findByText("a.txt");
  fireEvent.click(link("Tab mới"));
  fireEvent.click(await waitFor(() => link("Google Drive")));
  await waitFor(() => expect(show).toHaveBeenCalled());
  fireEvent.click(link("Đóng tab Google Drive"));
  await waitFor(() => expect(screen.queryByRole("button", { name: "Đóng tab Google Drive" })).toBeNull());
  expect(close).not.toHaveBeenCalled();
  opened();
  await waitFor(() => expect(close).toHaveBeenCalledWith("google"));
});
