import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

afterEach(() => localStorage.clear());

async function search(text: string) {
  fireEvent.keyDown(window, { key: "k", ctrlKey: true });
  const box = await screen.findByRole("searchbox", { name: /^Tìm trong/ });
  fireEvent.change(box, { target: { value: text } });
}

it("tìm bằng Windows trong thư mục hoặc cả máy, và lưu câu tìm", async () => {
  const ipc = fakeIpc(["a.txt"]);
  const find = vi.fn(async () => ({ files: [{ name: "trong.txt", folder: "C:\\y", size: 1, modifiedMs: 0, isFolder: false }], complete: true }));
  ipc.findWindows = find;
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  await screen.findByText("a.txt");
  await search("khoa");
  fireEvent.click(await screen.findByRole("button", { name: "Lưu câu tìm" }));
  expect(JSON.parse(localStorage.getItem("sfe.searches")!).saved).toEqual(["khoa"]);
  fireEvent.click(screen.getByRole("button", { name: "Tìm trong nội dung file" }));
  expect(await screen.findByText("trong.txt")).toBeTruthy();
  expect(find).toHaveBeenLastCalledWith("khoa", "C:\\x");
  fireEvent.click(screen.getByRole("button", { name: "Đóng kết quả này" }));
  fireEvent.click(screen.getByRole("button", { name: "Tìm trên cả máy" }));
  expect(find).toHaveBeenLastCalledWith("khoa", null);
  await search("");
  fireEvent.click(await screen.findByRole("button", { name: "khoa" }));
  expect((screen.getByRole("searchbox", { name: /^Tìm trong/ }) as HTMLInputElement).value).toBe("khoa");
});
