import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

function start(path = "C:\\x\\y", names = ["a.txt", "b.txt"]) {
  const ipc = fakeIpc(names);
  const opened: string[] = [];
  const openDir = ipc.openDir;
  ipc.openDir = (p, v, on) => (opened.push(p), openDir(p, v, on));
  render(<App ipc={ipc} initialPath={path} />);
  return { ipc, opened, last: () => opened[opened.length - 1] };
}
const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });
const rowOf = (name: string) => screen.getByRole("row", { name: new RegExp(`^${name}`) });

it("lên cha, quay lại, tiến tới", async () => {
  const { last } = start();
  await screen.findByText("a.txt");
  expect(button("Quay lại").disabled).toBe(true);
  fireEvent.click(button("Lên thư mục cha"));
  expect(last()).toBe("C:\\x");
  fireEvent.click(button("Quay lại"));
  expect(last()).toBe("C:\\x\\y");
  fireEvent.click(button("Tiến tới"));
  expect(last()).toBe("C:\\x");
});

it("lên cha thì chọn sẵn thư mục vừa rời", async () => {
  const { ipc } = start();
  ipc.findIds = vi.fn(async () => [1]);
  await screen.findByText("a.txt");
  fireEvent.click(button("Lên thư mục cha"));
  await waitFor(() => expect(rowOf("b.txt").getAttribute("aria-selected")).toBe("true"));
  expect(ipc.findIds).toHaveBeenCalledWith(2, ["y"]);
});

it("bấm một cấp trong đường dẫn thì mở cấp đó", async () => {
  const { last } = start();
  await screen.findByText("a.txt");
  fireEvent.click(button("C:"));
  expect(last()).toBe("C:\\");
  expect(button("Lên thư mục cha").disabled).toBe(true);
});

it("Ctrl L để gõ đường dẫn", async () => {
  const { last } = start();
  await screen.findByText("a.txt");
  fireEvent.keyDown(document.body, { key: "l", ctrlKey: true });
  const box = screen.getByRole<HTMLInputElement>("textbox", { name: "Đường dẫn" });
  expect(box.value).toBe("C:\\x\\y");
  fireEvent.change(box, { target: { value: " D:\\z " } });
  fireEvent.submit(box.closest("form")!);
  expect(last()).toBe("D:\\z");
});

it("Backspace lên cha, trừ khi đang gõ trong ô", async () => {
  const { opened, last } = start();
  await screen.findByText("a.txt");
  fireEvent.keyDown(screen.getByRole("searchbox", { name: "Lọc theo tên" }), { key: "Backspace" });
  expect(opened).toHaveLength(1);
  fireEvent.keyDown(document.body, { key: "Backspace" });
  expect(last()).toBe("C:\\x");
});

it("F5 đọc lại thư mục và không tải lại cả trang", async () => {
  const { opened } = start();
  await screen.findByText("a.txt");
  const passed = fireEvent.keyDown(document.body, { key: "F5" });
  expect(passed).toBe(false);
  await waitFor(() => expect(opened).toHaveLength(2));
});

it("lọc ẩn mục đang chọn thì bỏ chọn nó", async () => {
  start();
  fireEvent.click(await screen.findByText("b.txt"));
  const box = screen.getByRole("searchbox", { name: "Lọc theo tên" });
  fireEvent.change(box, { target: { value: "a" } });
  await waitFor(() => expect(screen.queryByRole("row", { name: /^b\.txt/ })).toBeNull());
  await screen.findByText("Chọn một file để xem");
  fireEvent.change(box, { target: { value: "không có" } });
  await screen.findByText("Không có mục nào khớp “không có”");
});

it("cột trái liệt kê thư mục hay dùng và ổ đĩa", async () => {
  const { ipc, last } = start();
  ipc.places = async () => ({ folders: [{ kind: "downloads", name: "Tải xuống", path: "C:\\dl" }], pinned: [], wsl: [], drives: [{ path: "D:\\", free: 5 * 1024 ** 3, total: 10 * 1024 ** 3 }] });
  window.dispatchEvent(new Event("focus"));
  fireEvent.click(await screen.findByRole("button", { name: "Tải xuống" }));
  expect(last()).toBe("C:\\dl");
  expect(screen.getByRole("button", { name: /D:.*5,0 GB trống/ })).toBeTruthy();
});

it("Esc đóng Cài đặt mà không bỏ chọn", async () => {
  start();
  fireEvent.click(await screen.findByText("b.txt"));
  fireEvent.click(button("Cài đặt"));
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(screen.queryByRole("dialog", { name: "Cài đặt" })).toBeNull();
  expect(rowOf("b.txt").getAttribute("aria-selected")).toBe("true");
});

/** Hold the response of an IPC command to resolve it at the desired moment. */
function held<A extends unknown[], R>(answer: (...args: A) => Promise<R>) {
  const waiting: Array<() => Promise<void>> = [];
  const call = (...args: A) =>
    new Promise<R>((resolve) => {
      waiting.push(async () => resolve(await answer(...args)));
    });
  return { call, waiting };
}
const chosenText = () => document.querySelector("footer")!.textContent;

it("Ctrl A trả về muộn không chọn nhầm ở thư mục mới", async () => {
  const { ipc } = start();
  const slow = held(ipc.idsIn);
  ipc.idsIn = slow.call;
  await screen.findByText("a.txt");
  fireEvent.keyDown(document.body, { key: "a", ctrlKey: true });
  fireEvent.click(button("Lên thư mục cha"));
  await screen.findByText("a.txt");
  await act(() => slow.waiting[0]());
  expect(chosenText()).not.toContain("đã chọn");
});

it("lên cha từ thư mục đang bị ẩn thì không chọn mục không thấy", async () => {
  const { ipc } = start();
  ipc.findIds = async () => [1];
  ipc.visibleIds = vi.fn(async () => []);
  await screen.findByText("a.txt");
  fireEvent.click(button("Lên thư mục cha"));
  await waitFor(() => expect(ipc.visibleIds).toHaveBeenCalled());
  await act(async () => {});
  expect(chosenText()).not.toContain("đã chọn");
});

it("câu trả lời lọc cũ về sau không bỏ chọn mục đang thấy", async () => {
  const { ipc } = start();
  fireEvent.click(await screen.findByText("b.txt"));
  const slow = held(ipc.visibleIds);
  ipc.visibleIds = slow.call;
  // Capture the response at call time: empty on the first call, containing b on the next.
  const answers = [[] as number[], [1]];
  ipc.visibleIds = ((...args: [number, number[]]) => {
    const now = answers.shift() ?? [1];
    return new Promise<number[]>((resolve) => slow.waiting.push(async () => resolve(args && now)));
  }) as typeof ipc.visibleIds;
  const box = screen.getByRole("searchbox", { name: "Lọc theo tên" });
  fireEvent.change(box, { target: { value: "a" } });
  await waitFor(() => expect(slow.waiting).toHaveLength(1));
  fireEvent.change(box, { target: { value: "" } });
  await waitFor(() => expect(slow.waiting).toHaveLength(2));
  await act(() => slow.waiting[1]());
  await act(() => slow.waiting[0]());
  expect(chosenText()).toContain("đã chọn 1");
});

it("đang mở Cài đặt thì phím tắt không tác động phía sau", async () => {
  const { opened } = start();
  fireEvent.click(await screen.findByText("b.txt"));
  fireEvent.click(button("Cài đặt"));
  for (const key of ["Backspace", "ArrowUp", "F5"]) fireEvent.keyDown(document.body, { key });
  await act(async () => {});
  expect(opened).toHaveLength(1);
  expect(rowOf("b.txt").getAttribute("aria-selected")).toBe("true");
  // F5 must still be blocked, otherwise WebView2 reloads the entire page.
  expect(fireEvent.keyDown(document.body, { key: "F5" })).toBe(false);
});

it("AltGr gõ ký tự, không bị coi là Ctrl", async () => {
  start();
  await screen.findByText("a.txt");
  expect(fireEvent.keyDown(document.body, { key: "e", ctrlKey: true, altKey: true })).toBe(true);
});

it("phím trong khung chi tiết không điều khiển danh sách", async () => {
  start();
  fireEvent.click(await screen.findByText("b.txt"));
  const pane = screen.getByRole("complementary", { name: "Chi tiết" });
  expect(pane.getAttribute("tabindex")).toBe("-1");
  expect(fireEvent.keyDown(pane, { key: "a", ctrlKey: true })).toBe(true);
  fireEvent.keyDown(pane, { key: "ArrowDown" });
  expect(rowOf("b.txt").getAttribute("aria-selected")).toBe("true");
});

it("đọc thư mục lỗi thì chân trang thôi ghi đang đọc", async () => {
  const { ipc } = start();
  ipc.openDir = async (_path, _view, on) => {
    on({ type: "failed", error: { code: "denied", message: "Không có quyền mở thư mục này." } as never });
    return 9;
  };
  fireEvent.click(button("Lên thư mục cha"));
  await screen.findByText("Không có quyền mở thư mục này.");
  expect(chosenText()).not.toContain("đang đọc");
});
