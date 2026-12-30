import { act, renderHook, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { fakeIpc, view } from "./fakeIpc";
import { MAX_BLOCKS, RETRY_MS, useListing } from "./useListing";

it("bỏ trang của version cũ", async () => {
  const ipc = fakeIpc(["a", "b"]);
  ipc.holdRows = true;
  const { result, rerender } = renderHook((v) => useListing(ipc, "C:\\x", v), { initialProps: view() });
  await waitFor(() => expect(result.current.session).toBeDefined());
  act(() => result.current.ensure(0, 1)); // old request, held back
  rerender(view({ desc: true }));
  await waitFor(() => expect(result.current.version).toBe(2));
  await act(async () => ipc.releaseRows()); // newer page arrives first, old page arrives last
  expect(result.current.row(0)?.name).toBe("b");
});

const many = (n: number) => Array.from({ length: n }, (_, i) => `f${i}`);

async function opened(ipc: ReturnType<typeof fakeIpc>) {
  const hook = renderHook(() => useListing(ipc, "C:\\x", view()));
  await waitFor(() => expect(hook.result.current.session).toBeDefined());
  return hook.result;
}

it("trang tải lỗi được xin lại", async () => {
  const ipc = fakeIpc(["a", "b"]);
  const rows = ipc.rows;
  const asked = vi.fn();
  ipc.rows = (s, start, len) => (asked.mock.calls.length ? (asked(), rows(s, start, len)) : (asked(), Promise.reject({ code: "io" })));
  const result = await opened(ipc);
  act(() => result.current.ensure(0, 1));
  await waitFor(() => {
    result.current.ensure(0, 1);
    expect(result.current.row(0)?.name).toBe("a");
  });
  expect(asked).toHaveBeenCalledTimes(2);
});

it("lỗi mãi thì thôi sau 3 lần", async () => {
  const ipc = fakeIpc(["a"]);
  ipc.rows = vi.fn(() => Promise.reject({ code: "io" }));
  const result = await opened(ipc);
  for (let i = 0; i < 6; i++) {
    await act(async () => {
      result.current.ensure(0, 0);
      await new Promise((r) => setTimeout(r, RETRY_MS + 30));
    });
  }
  expect(ipc.rows).toHaveBeenCalledTimes(3);
});

it("chỉ giữ một số trang gần nhất", async () => {
  const result = await opened(fakeIpc(many((MAX_BLOCKS + 5) * 200)));
  for (let block = 0; block < MAX_BLOCKS + 5; block++) {
    await act(async () => result.current.ensure(block * 200, block * 200 + 1));
  }
  expect(result.current.row(0)).toBeUndefined();
  expect(result.current.row((MAX_BLOCKS + 4) * 200)?.name).toBe(`f${(MAX_BLOCKS + 4) * 200}`);
});
