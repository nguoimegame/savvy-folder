import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

const rowOf = (name: string) => screen.getByRole("row", { name: new RegExp(`^${name}`) });
const key = (k: string, init: KeyboardEventInit = {}, on: Element = document.body) => fireEvent.keyDown(on, { key: k, ...init });
const chosen = () => screen.queryAllByRole("row", { selected: true }).length;

async function open(names = ["f0", "f1", "f2"]) {
  const ipc = fakeIpc(names);
  render(<App ipc={ipc} initialPath="C:\x" />);
  await screen.findByText(names[0]);
  return ipc;
}

describe("không đụng nhầm thứ phía sau", () => {
  it("Delete không đụng lựa chọn đã bị kết quả của Windows che", async () => {
    const ipc = await open();
    const remove = vi.spyOn(ipc, "fileDelete");
    key("k", { ctrlKey: true });
    fireEvent.change(screen.getByRole("searchbox", { name: /Tìm/ }), { target: { value: "f" } });
    fireEvent.click(await screen.findByRole("row", { name: /^f1/ }));
    fireEvent.click(screen.getByRole("button", { name: "Tìm trên cả máy" }));
    key("Delete");
    expect(remove).not.toHaveBeenCalled();
    // Down arrow in the search box must not select in the hidden table either.
    key("ArrowDown", {}, screen.getByRole("searchbox", { name: /Tìm/ }));
    await act(async () => {});
    key("Delete");
    expect(remove).not.toHaveBeenCalled();
  });

  it("menu đang mở giữ phím lại, và Cắt đúng mục đã bấm phải", async () => {
    const ipc = await open();
    const copy = vi.spyOn(ipc, "fileClipboard");
    fireEvent.contextMenu(rowOf("f1"));
    key("a", { ctrlKey: true }, screen.getByRole("menu"));
    expect(chosen()).toBe(1);
    fireEvent.click(rowOf("f2")); // change selection while the menu is still open
    fireEvent.click(screen.getByRole("menuitem", { name: "Cắt" }));
    expect(copy).toHaveBeenCalledExactlyOnceWith(1, [1], true);
  });

  it("hộp thoại đang mở thì phím tắt phía sau đứng yên", async () => {
    const ipc = await open();
    const remove = vi.spyOn(ipc, "fileDelete");
    fireEvent.click(rowOf("f1"));
    key("Delete", { shiftKey: true });
    const dialog = screen.getByRole("dialog");
    const inside = screen.getByRole("button", { name: "Hủy" });
    for (const on of [inside, document.body]) {
      key("t", { ctrlKey: true }, on);
      key("Delete", {}, on);
      key("a", { ctrlKey: true }, on);
    }
    expect(remove).not.toHaveBeenCalled();
    expect(screen.getAllByRole("tab")).toHaveLength(1);
    expect(chosen()).toBe(1);
    // F5 must still be blocked, otherwise WebView2 reloads the page.
    expect(fireEvent.keyDown(inside, { key: "F5" })).toBe(false);
    key("Escape");
    expect(dialog.isConnected).toBe(false);
  });

  it("đóng tab đích trong lúc đang chờ chuyển sang thì không sập", async () => {
    const ipc = await open();
    key("t", { ctrlKey: true });
    await screen.findByText("f0");
    expect(screen.getAllByRole("tab")).toHaveLength(2);
    fireEvent.click(rowOf("f1"));
    let answer!: (names: string[]) => void;
    ipc.namesOf = () => new Promise((resolve) => (answer = resolve));
    const [first] = screen.getAllByRole("tab");
    fireEvent.click(first);
    fireEvent(first, new MouseEvent("auxclick", { bubbles: true, button: 1 }));
    expect(screen.getAllByRole("tab")).toHaveLength(1);
    await act(async () => answer(["f1"]));
    expect(screen.getAllByRole("tab")).toHaveLength(1);
  });

  it("Esc đóng mọi hộp thoại, kể cả khi con trỏ đã lọt ra ngoài", async () => {
    await open();
    key("p", { ctrlKey: true, shiftKey: true });
    fireEvent.change(screen.getByRole("combobox"), { target: { value: "file trung" } });
    key("Enter", {}, screen.getByRole("combobox"));
    await screen.findByRole("dialog", { name: "File trùng" });
    key("Escape");
    expect(screen.queryByRole("dialog", { name: "File trùng" })).toBeNull();
  });
});
