import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it } from "vitest";
import { App } from "../App";
import { fakeIpc } from "./fakeIpc";

it("hiện lỗi không có quyền và cho thử lại", async () => {
  const ipc = fakeIpc([], { fail: { code: "accessDenied", message: "Bạn không có quyền mở thư mục này." } });
  render(<App ipc={ipc} initialPath="C:\x" />);
  await screen.findByText("Bạn không có quyền mở thư mục này.");
  fireEvent.click(screen.getByRole("button", { name: "Thử lại" }));
  await waitFor(() => expect(ipc.opened).toBe(2));
});

it("báo thư mục trống", async () => {
  render(<App ipc={fakeIpc([])} initialPath="C:\x" />);
  await screen.findByText("Thư mục này đang trống");
});
