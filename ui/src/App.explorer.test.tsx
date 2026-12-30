import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

/** Right-click and open the Windows context menu. */
const windowsMenu = (on: Element) => {
  fireEvent.contextMenu(on);
  fireEvent.click(screen.getByRole("menuitem", { name: "Menu Windows đầy đủ…" }));
};

const rowOf = (name: string) => screen.getByRole("row", { name: new RegExp(`^${name}`) });

const doubleClick = (el: HTMLElement) => {
  fireEvent.click(el, { detail: 1 });
  fireEvent.click(el, { detail: 2 });
  fireEvent.doubleClick(el, { detail: 2 });
};

it("bấm đúp file thì mở nó, lỗi thì báo", async () => {
  const ipc = fakeIpc(["f0", "f1"]);
  ipc.openItem = vi.fn(async () => {});
  render(<App ipc={ipc} initialPath="C:\x" />);
  doubleClick(await screen.findByText("f1"));
  expect(ipc.openItem).toHaveBeenCalledExactlyOnceWith(1, 1);
  ipc.openItem = async () => Promise.reject({ code: "io", message: "Không mở được." });
  doubleClick(screen.getByText("f0"));
  expect(await screen.findByText("Không mở được.")).toBeTruthy();
});

it("sau một lệnh trong menu, vẫn ở chỗ cũ và giữ mục đang chọn", async () => {
  const ipc = fakeIpc(["f0", "f1", "f2"]);
  ipc.showContextMenu = async () => "invoked" as never;
  // On refresh, the folder changed: f2's old id is no longer valid, and the browser scrolls to top.
  const openDir = ipc.openDir;
  ipc.openDir = async (path, view, onEvent) => {
    if (ipc.opened === 1) document.querySelector(".scroller")!.scrollTop = 0;
    return openDir(path, view, onEvent);
  };
  ipc.findIds = vi.fn(async (_session: number, names: string[]) => (names.includes("f2") ? [1] : []));
  ipc.rows = async (session) => {
    const names = session === 1 ? ["f0", "f1", "f2"] : ["f0", "f2", "f3"];
    const rows = names.map((name, id) => ({ id, name, ext: "txt", kind: "file" as const, size: 1, modifiedMs: 0, cloudOnly: false }));
    return { version: 1, total: 3, rows };
  };
  render(<App ipc={ipc} initialPath="C:\x" />);
  await screen.findByText("f2");
  document.querySelector(".scroller")!.scrollTop = 500;
  windowsMenu(rowOf("f2"));

  await screen.findByText("f3");
  await waitFor(() => expect(rowOf("f2").getAttribute("aria-selected")).toBe("true"));
  expect(ipc.findIds).toHaveBeenCalledExactlyOnceWith(2, ["f2"]);
  expect(rowOf("f0").getAttribute("aria-selected")).toBe("false");
  expect(document.querySelector(".scroller")!.scrollTop).toBe(500);
});
