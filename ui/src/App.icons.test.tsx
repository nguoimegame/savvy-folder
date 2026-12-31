/** Every command has an icon, and no two in the same menu look alike. */
import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

function start() {
  const ipc = fakeIpc(["a.zip", "kho"], { folders: ["kho"] });
  ipc.places = async () => ({
    folders: [],
    pinned: [{ name: "ghim", path: "C:\\ghim" }],
    drives: [{ path: "D:\\", free: 1, total: 2, removable: true }],
    wsl: [],
  });
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
}
const drawn = (roots: HTMLElement[]) => roots.map((root) => [root.getAttribute("aria-label") ?? root.textContent, root.querySelector("svg path")?.getAttribute("d")] as const);
function check(roots: HTMLElement[]) {
  const icons = drawn(roots);
  expect(icons.length).toBeGreaterThan(2);
  expect(icons.filter(([, path]) => !path).map(([label]) => label)).toEqual([]);
  const paths = icons.map(([, path]) => path);
  expect(icons.filter(([, path], i) => paths.indexOf(path) !== i).map(([label]) => label)).toEqual([]);
}
const menu = () => screen.getAllByRole("menuitem");

it.each(["a.zip", "kho"])("menu của %s", async (name) => {
  start();
  fireEvent.contextMenu(await screen.findByText(name));
  await screen.findByRole("menu");
  check(menu());
});

it("menu của ổ đĩa và mục đã ghim ở cột trái", async () => {
  start();
  fireEvent.contextMenu(await screen.findByRole("button", { name: /^D:/ }));
  check(menu());
  fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
  fireEvent.contextMenu(screen.getByRole("button", { name: "ghim" }));
  check(menu());
});

it("menu Chọn, và các lệnh trong menu Kiểu xem", async () => {
  start();
  await screen.findByText("kho");
  fireEvent.click(screen.getByRole("button", { name: "Chọn" }));
  check(menu());
  fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
  fireEvent.click(screen.getByRole("button", { name: "Kiểu xem" }));
  // The other entries are on/off choices: their icon column shows the check mark.
  check(menu().filter((item) => item.getAttribute("aria-label")!.endsWith("…")));
});

it("các trang Cài đặt", async () => {
  start();
  await screen.findByText("kho");
  fireEvent.click(screen.getByRole("button", { name: "Cài đặt" }));
  check(await screen.findAllByRole("tab").then((tabs) => tabs.filter((tab) => tab.closest("[role=dialog]"))));
});
