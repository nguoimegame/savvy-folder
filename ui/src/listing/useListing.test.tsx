import { act, renderHook, waitFor } from "@testing-library/react";
import { expect, it } from "vitest";
import { fakeIpc, view } from "./fakeIpc";
import { useListing } from "./useListing";

it("bỏ trang của version cũ", async () => {
  const ipc = fakeIpc(["a", "b"]);
  ipc.holdRows = true;
  const { result, rerender } = renderHook((v) => useListing(ipc, "C:\\x", v), { initialProps: view() });
  await waitFor(() => expect(result.current.session).toBeDefined());
  act(() => result.current.ensure(0, 1)); // yêu cầu cũ, bị giữ lại
  rerender(view({ desc: true }));
  await waitFor(() => expect(result.current.version).toBe(2));
  await act(async () => ipc.releaseRows()); // trang mới về trước, trang cũ về sau cùng
  expect(result.current.row(0)?.name).toBe("b");
});
