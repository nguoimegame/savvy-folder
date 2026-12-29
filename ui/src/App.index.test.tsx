import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

const progress = { images: 3, imagesTotal: 10, documents: 0, documentsTotal: 0 };

it("cài đặt Chỉ mục thêm thư mục đang mở, bật lên và hiện tiến độ", async () => {
  const ipc = fakeIpc(["a.txt"]);
  ipc.indexSettings = vi.fn(async () => ({ enabled: false, roots: [], progress }));
  ipc.setIndexSettings = vi.fn(async (enabled: boolean, roots: string[]) => ({ enabled, roots, progress }));
  render(<App ipc={ipc} initialPath="C:\x" />);
  await screen.findByText("a.txt");
  fireEvent.click(screen.getByRole("button", { name: "Cài đặt" }));
  fireEvent.click(await screen.findByRole("tab", { name: "Chỉ mục" }));
  fireEvent.click(await screen.findByRole("button", { name: "Thêm thư mục đang mở" }));
  await waitFor(() => expect(ipc.setIndexSettings).toHaveBeenCalledWith(false, ["C:\\x"]));
  fireEvent.click(await screen.findByRole("checkbox", { name: "Đọc trước các thư mục dưới đây" }));
  await waitFor(() => expect(ipc.setIndexSettings).toHaveBeenCalledWith(true, ["C:\\x"]));
  expect(screen.getByText("Đã đọc 3/10 ảnh và PDF.")).toBeTruthy();
});
