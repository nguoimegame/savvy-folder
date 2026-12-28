import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { App } from "./App";
import { fakeIpc } from "./listing/fakeIpc";

afterEach(() => vi.useRealTimers());

const rowOf = (name: string) => screen.getByRole("row", { name: new RegExp(`(^| )${name}`) });

async function start() {
  const ipc = fakeIpc(["goi.zip", "b.7z"]);
  render(<App ipc={ipc} initialPath={"C:\\x"} />);
  await screen.findByText("goi.zip");
  return ipc;
}

it("file 7z có nút Giải nén", async () => {
  const ipc = await start();
  const extract = vi.spyOn(ipc, "zipExtract");
  fireEvent.click(rowOf("b\\.7z"));
  fireEvent.click(screen.getByRole("button", { name: "Giải nén" }));
  expect(extract).toHaveBeenCalledWith(1, [1]);
});

it("ZIP có mật khẩu thì hỏi rồi làm lại", async () => {
  const ipc = await start();
  const done = { message: "Đã giải nén", names: [], undoable: true };
  const extract = vi.fn().mockRejectedValueOnce({ code: "password", message: "File ZIP này có mật khẩu." }).mockResolvedValue(done);
  ipc.zipExtract = extract;
  const password = vi.spyOn(ipc, "zipPassword");
  fireEvent.click(rowOf("goi\\.zip"));
  fireEvent.click(screen.getByRole("button", { name: "Giải nén" }));
  const box = (await screen.findByLabelText("Mật khẩu")) as HTMLInputElement;
  expect(box.type).toBe("password");
  fireEvent.change(box, { target: { value: "bi-mat" } });
  fireEvent.submit(box.closest("form")!);
  expect(password).toHaveBeenCalledWith("bi-mat");
  await waitFor(() => expect(extract).toHaveBeenCalledTimes(2));
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("giải nén lâu thì hiện phần trăm và nút Hủy", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const ipc = await start();
  let finish!: (v: never) => void;
  ipc.zipExtract = () => new Promise((_, reject) => (finish = reject));
  ipc.zipProgress = async () => ({ done: 45, total: 100 });
  const cancel = vi.spyOn(ipc, "zipCancel");
  fireEvent.click(rowOf("goi\\.zip"));
  fireEvent.click(screen.getByRole("button", { name: "Giải nén" }));
  await act(() => vi.advanceTimersByTimeAsync(700));
  expect(screen.getByRole("progressbar").getAttribute("value")).toBe("45");
  fireEvent.click(screen.getByRole("button", { name: "Hủy" }));
  expect(cancel).toHaveBeenCalledOnce();
  await act(async () => finish({ code: "cancelled", message: "Đã hủy." } as never));
  expect(screen.queryByRole("progressbar")).toBeNull();
});
