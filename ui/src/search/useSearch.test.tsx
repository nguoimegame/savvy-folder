import { act, renderHook, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import type { SearchOpened, SearchView } from "../ipc";
import { fakeIpc, searchView } from "../listing/fakeIpc";
import { useSearch } from "./useSearch";

const names = ["ke hoach", "ke khai", "khac"];

function render(ipc: ReturnType<typeof fakeIpc>, query: string, path: string | undefined = "C:\\x") {
  const initialProps = { path, view: searchView({ query }) } as { path?: string; view: SearchView };
  const hook = renderHook(({ path, view }) => useSearch(ipc, path, view), { initialProps });
  const type = (query: string) => hook.rerender({ path, view: searchView({ query }) });
  const shown = () => {
    hook.result.current.ensure(0, 9);
    return Array.from({ length: hook.result.current.total }, (_, i) => hook.result.current.row(i)?.name);
  };
  const shows = (expected: string[]) => waitFor(() => expect(shown()).toEqual(expected));
  return { ...hook, type, shows };
}

it("không tìm thì không gọi lệnh", async () => {
  const ipc = fakeIpc(names);
  const closeDir = vi.spyOn(ipc, "closeDir");
  const { result, unmount } = renderHook(() => useSearch(ipc, undefined, searchView({ query: "ke" })));
  await act(async () => {});
  expect(ipc.searches).toHaveLength(0);
  expect(result.current.session).toBeUndefined();
  unmount();
  expect(closeDir).not.toHaveBeenCalled();
});

it("hiện kết quả và trạng thái", async () => {
  const ipc = fakeIpc(names);
  ipc.reopen = { gap: true };
  const { result, shows } = render(ipc, "ke");
  await shows(["ke hoach", "ke khai"]);
  expect(result.current).toMatchObject({ done: true, status: { read: 3, phase: "done" }, opened: { gap: true } });
  act(() => ipc.searchStatus({ phase: "reading" }));
  expect(result.current.done).toBe(false);
  const stop = vi.spyOn(ipc, "searchStop");
  act(() => result.current.stop());
  expect(stop).toHaveBeenCalledWith(result.current.session);
});

it("chỉ gửi câu mới nhất", async () => {
  const ipc = fakeIpc(names);
  const { type, shows } = render(ipc, "");
  await waitFor(() => expect(ipc.searches).toHaveLength(1));
  const setView = ipc.searchSetView;
  const release: (() => void)[] = [];
  const sent: string[] = [];
  ipc.searchSetView = async (session, view) => {
    sent.push(view.query);
    await new Promise<void>((resolve) => release.push(resolve));
    return setView(session, view);
  };
  await act(async () => type("k"));
  for (const query of ["ke", "ke h", "ke ho"]) await act(async () => type(query));
  await act(async () => release.shift()!());
  await act(async () => release.shift()!());
  await shows(["ke hoach"]);
  expect(sent).toEqual(["k", "ke ho"]);
});

it("câu sai giữ kết quả", async () => {
  const ipc = fakeIpc(names);
  const { result, type, shows } = render(ipc, "ke");
  await shows(["ke hoach", "ke khai"]);
  const setView = ipc.searchSetView;
  ipc.searchSetView = () => Promise.reject({ code: "invalid", message: "Không hiểu điều kiện" });
  type("size:abc");
  await waitFor(() => expect(result.current.queryError).toBe("Không hiểu điều kiện"));
  await shows(["ke hoach", "ke khai"]);
  ipc.searchSetView = setView;
  type("khac");
  await shows(["khac"]);
  expect(result.current.queryError).toBeUndefined();
});

it("câu đã sai từ lúc mở cũng được báo", async () => {
  const ipc = fakeIpc(names);
  ipc.reopen = { error: { code: "invalid", message: "Không hiểu điều kiện" } };
  const { result, type, shows } = render(ipc, "size:abc");
  await waitFor(() => expect(result.current.queryError).toBe("Không hiểu điều kiện"));
  type("ke");
  await shows(["ke hoach", "ke khai"]);
  expect(result.current.queryError).toBeUndefined();
});

it("giữ các dòng cũ trong lúc chờ trang mới", async () => {
  const ipc = fakeIpc(names);
  const { result, shows } = render(ipc, "ke");
  await shows(["ke hoach", "ke khai"]);
  ipc.holdRows = true;
  act(() => ipc.searchStatus({ version: 50 }));
  expect(result.current.version).toBe(50);
  expect(result.current.row(1)?.name).toBe("ke khai");
  expect(result.current.find(0)?.name).toBe("ke hoach");
});

it("rời tìm kiếm", async () => {
  const ipc = fakeIpc(names);
  const closeDir = vi.spyOn(ipc, "closeDir");
  const first = render(ipc, "ke");
  await first.shows(["ke hoach", "ke khai"]);
  first.rerender({ path: undefined, view: searchView() });
  expect(closeDir).toHaveBeenCalledTimes(1);
  expect(first.result.current).toMatchObject({ total: 0, session: undefined, status: undefined });
  act(() => ipc.searchStatus());
  expect(first.result.current.status).toBeUndefined();

  // Đã rời rồi `searchOpen` mới trả lời.
  let answer = (_: SearchOpened) => {};
  ipc.searchOpen = () => new Promise((resolve) => (answer = resolve));
  const second = render(ipc, "ke");
  second.unmount();
  expect(closeDir).toHaveBeenCalledTimes(1);
  await act(async () => answer({ session: 7, reused: false, gap: false, error: null }));
  expect(closeDir).toHaveBeenCalledTimes(2);
  expect(closeDir).toHaveBeenLastCalledWith(7);
});

it("reload đọc lại từ đầu với câu đang gõ", async () => {
  const ipc = fakeIpc(names);
  const { result, type, shows } = render(ipc, "ke");
  await shows(["ke hoach", "ke khai"]);
  type("khac");
  await shows(["khac"]);
  act(() => result.current.reload());
  await shows(["khac"]);
  expect(ipc.searches).toEqual([
    { path: "C:\\x", force: false, query: "ke" },
    { path: "C:\\x", force: true, query: "khac" },
  ]);
});

it("lỗi đọc thư mục và lỗi mở đều hiện ra", async () => {
  const ipc = fakeIpc(names);
  const { result, shows } = render(ipc, "ke");
  await shows(["ke hoach", "ke khai"]);
  act(() => ipc.searchEvent({ type: "failed", error: { code: "notFound", message: "Mất rồi" } }));
  expect(result.current.error?.message).toBe("Mất rồi");
  ipc.searchOpen = () => Promise.reject({ code: "io", message: "Hỏng" });
  act(() => result.current.reload());
  await waitFor(() => expect(result.current.error?.message).toBe("Hỏng"));
});
