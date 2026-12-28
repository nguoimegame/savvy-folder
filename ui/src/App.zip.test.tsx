import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

function start() {
  const ipc = fakeIpc(["goi.zip", "a.txt"]);
  ipc.zipCompress = vi.fn(ipc.zipCompress);
  ipc.zipExtract = vi.fn(ipc.zipExtract);
  ipc.openDir = vi.fn(ipc.openDir);
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  return { ipc };
}
const rowOf = (name: string) => screen.getByRole("row", { name: new RegExp(`(^| )${name}`) });

it("chọn file thì có nút Nén, chọn file ZIP thì có thêm Giải nén", async () => {
  const { ipc } = start();
  await screen.findByText("a.txt");
  expect(screen.queryByRole("button", { name: "Nén" })).toBeNull();
  fireEvent.click(rowOf("a\\.txt"));
  expect(screen.queryByRole("button", { name: "Giải nén" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Nén" }));
  expect(ipc.zipCompress).toHaveBeenCalledWith(1, [1]);
  await screen.findByText("a.txt");
  fireEvent.click(rowOf("goi\\.zip"));
  fireEvent.click(screen.getByRole("button", { name: "Giải nén" }));
  expect(ipc.zipExtract).toHaveBeenCalledWith(expect.any(Number), [0]);
});

it("bấm đúp file ZIP thì vào xem bên trong, ở đó chỉ có Giải nén", async () => {
  const { ipc } = start();
  await screen.findByText("goi.zip");
  fireEvent.click(rowOf("goi\\.zip"));
  fireEvent.doubleClick(rowOf("goi\\.zip"));
  await waitFor(() => expect(ipc.openDir).toHaveBeenLastCalledWith("C:\\x\\goi.zip", expect.anything(), expect.anything()));
  expect(await screen.findByRole("button", { name: "Giải nén" })).toBeTruthy();
});
