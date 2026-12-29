import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

it("khung chi tiết cho biết file tải từ đâu và file nào cùng nguồn", async () => {
  const ipc = fakeIpc(["a.zip"]);
  ipc.fileSource = vi.fn(async () => ({ url: "https://kho.vn/a.zip", site: "kho.vn" }));
  ipc.sameSource = vi.fn(async () => [{ name: "b.zip", folder: "C:\\x" }]);
  render(<App ipc={ipc} initialPath="C:\x" />);
  fireEvent.click(await screen.findByText("a.zip"));
  if (!screen.queryByRole("complementary", { name: "Chi tiết" })) fireEvent.click(screen.getByRole("button", { name: "Hiện chi tiết" }));
  expect(await screen.findByText("Tải từ kho.vn")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "File cùng nguồn" }));
  expect(await screen.findByRole("button", { name: "b.zip" })).toBeTruthy();
});
