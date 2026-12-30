import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

it("dải tab là thanh tiêu đề: kéo được và có ba nút cửa sổ", async () => {
  const ipc = fakeIpc(["a.txt"]);
  const minimize = vi.spyOn(ipc, "minimizeWindow");
  const maximize = vi.spyOn(ipc, "toggleMaximize");
  const close = vi.spyOn(ipc, "closeWindow");
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  await screen.findByText("a.txt");
  const tabs = screen.getByRole("tablist", { name: "Tab" });
  expect(tabs.closest("[data-tauri-drag-region]")).toBeTruthy();
  // Window buttons are not tabs and do not scroll with the tabs.
  expect(tabs.contains(screen.getByRole("button", { name: "Đóng cửa sổ" }))).toBe(false);
  fireEvent.click(screen.getByRole("button", { name: "Thu nhỏ" }));
  fireEvent.click(screen.getByRole("button", { name: "Phóng to" }));
  fireEvent.click(screen.getByRole("button", { name: "Đóng cửa sổ" }));
  expect([minimize, maximize, close].map((f) => f.mock.calls.length)).toEqual([1, 1, 1]);
});

it("cửa sổ đang to thì nút phóng to thành nút thu về", async () => {
  const ipc = fakeIpc(["a.txt"]);
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  await screen.findByRole("button", { name: "Phóng to" });
  ipc.isMaximized = async () => true;
  fireEvent(window, new Event("resize"));
  expect(await screen.findByRole("button", { name: "Thu về" })).toBeTruthy();
});

it.each([
  ["C:\\Users\\a\\Music", "audio"],
  ["C:\\Users\\a\\OneDrive\\Documents", "doc"],
  ["C:\\Users\\a\\OneDrive - Cty\\Pictures", "image"],
  ["C:\\Users\\a\\constructor", "folder"],
  ["C:\\x\\Music", "folder"],
  ["D:\\", "drive"],
])("icon của tab %s", async (path, icon) => {
  render(<App ipc={fakeIpc(["a.txt"])} initialPath={path} />);
  await screen.findByText("a.txt");
  expect(screen.getByRole("tab").querySelector("svg")!.classList.contains(`ic-${icon}`)).toBe(true);
});
