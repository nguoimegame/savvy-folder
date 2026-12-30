import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { App } from "./App";
import type { DiffStatus, Manifest } from "./ipc";
import { fakeIpc } from "./listing/fakeIpc";

beforeEach(() => localStorage.clear());

const manifest: Manifest = { api: 1, id: "savvy-compare", name: "So sánh hai bên", version: "1", entry: "", extensions: [], maxBytes: 0, compare: { entry: "index.html", maxBytes: 100 } };
const diff = (rel: string, status: DiffStatus, isFolder = false) => ({ rel, status, isFolder, leftSize: 1, rightSize: 1, leftModifiedMs: 0, rightModifiedMs: 0 });

async function start(folders: boolean) {
  const ipc = fakeIpc(["a.txt", "b.txt"]);
  ipc.comparer = async () => manifest;
  ipc.rowPath = async (_session, id) => `C:\\x\\${id}`;
  ipc.comparePair = vi.fn(async () => [{ name: "l", isFolder: folders, size: 5 }, { name: "r", isFolder: folders, size: 5 }] as [never, never]);
  ipc.compareFolders = vi.fn(async () => ({ diffs: [diff("moi.txt", "onlyLeft"), diff("con", "same", true)], complete: true }));
  ipc.readCompared = vi.fn(async (_root: string, _rel: string, _offset: number, len: number) => new ArrayBuffer(len));
  ipc.compareStop = vi.fn(async () => {});
  ipc.syncFolders = vi.fn(async () => ({ message: "Đã chép 1 mục", names: [], undoable: true }));
  render(<App ipc={ipc} initialPath="C:\x" />);
  await screen.findByText("a.txt");
  return ipc;
}

async function menu(name: string, item: string) {
  fireEvent.contextMenu(screen.getByText(name));
  fireEvent.click(await screen.findByRole("menuitem", { name: item }));
}

/** The extension page: `ask` sends a request and waits for the app's answer. */
async function page() {
  const frame = await screen.findByTitle<HTMLIFrameElement>("So sánh hai bên");
  const post = vi.spyOn(frame.contentWindow!, "postMessage");
  const openId = Number(new URL(frame.src).searchParams.get("openId"));
  const send = (message: object) => act(async () => void window.dispatchEvent(new MessageEvent("message", { data: { sfe: 1, openId, ...message }, source: frame.contentWindow })));
  let requests = 0;
  const answered = (req: number) => post.mock.calls.map(([m]) => m).find((m) => m.req === req);
  const ask = async (message: object) => {
    const req = ++requests;
    await send({ ...message, req });
    return { req, reply: () => waitFor(() => expect(answered(req)).toBeTruthy()).then(() => answered(req)) };
  };
  const reply = async (message: object) => (await ask(message)).reply();
  await send({ type: "ready" });
  return { post, send, ask, reply };
}

it("chọn một file rồi so với file khác; extension chỉ đọc được hai file đó", async () => {
  const ipc = await start(false);
  await menu("a.txt", "Chọn để so sánh");
  await waitFor(async () => {
    fireEvent.contextMenu(screen.getByText("b.txt"));
    expect(await screen.findByRole("menuitem", { name: "So sánh với a.txt" })).toBeTruthy();
  });
  fireEvent.click(screen.getByRole("menuitem", { name: "So sánh với a.txt" }));
  const { post, reply } = await page();
  expect(ipc.comparePair).toHaveBeenCalledWith("C:\\x\\0", "C:\\x\\1");
  expect(post.mock.calls[0][0]).toMatchObject({ type: "open", left: { name: "l" }, right: { name: "r" }, maxBytes: 100 });
  expect((await reply({ type: "read", side: "right", rel: "", offset: 0, len: 5 })).type).toBe("data");
  expect(ipc.readCompared).toHaveBeenLastCalledWith("C:\\x\\1", "", 0, 5);
  for (const bad of [
    { type: "read", side: "right", rel: "..\\khac.txt", offset: 0, len: 5 },
    { type: "read", side: "giua", rel: "", offset: 0, len: 5 },
    { type: "read", side: "left", rel: "", offset: 90, len: 20 },
    { type: "list", content: false },
    { type: "copy", to: "left", rels: ["a"] },
  ]) expect((await reply(bad)).type).toBe("denied");
  expect(ipc.readCompared).toHaveBeenCalledTimes(1);
  expect(ipc.syncFolders).not.toHaveBeenCalled();
});

it("hai thư mục: chỉ đọc file đã liệt kê, chép phải qua hộp hỏi của app", async () => {
  const ipc = await start(true);
  fireEvent.click(screen.getByText("a.txt"));
  fireEvent.click(screen.getByText("b.txt"), { ctrlKey: true });
  await menu("b.txt", "So sánh hai mục đang chọn");
  const { ask, reply, send } = await page();
  const read = { type: "read", side: "left", rel: "moi.txt", offset: 0, len: 1 };
  expect((await reply(read)).type).toBe("denied");
  expect((await reply({ type: "list", content: true })).value.diffs).toHaveLength(2);
  expect(ipc.compareFolders).toHaveBeenCalledWith("C:\\x\\0", "C:\\x\\1", true);
  expect((await reply(read)).type).toBe("data");
  expect((await reply({ ...read, side: "right" })).type).toBe("denied");
  expect((await reply({ ...read, rel: "con" })).type).toBe("denied");
  expect((await reply({ type: "copy", to: "left", rels: ["moi.txt"] })).type).toBe("denied");
  expect((await reply({ type: "copy", to: "right", rels: ["moi.txt", "la.txt"] })).type).toBe("denied");

  const no = await ask({ type: "copy", to: "right", rels: ["moi.txt"] });
  const confirm = await screen.findByRole("dialog", { name: "Chép sang phải 1 ▶" });
  expect(within(confirm).getByText("moi.txt")).toBeTruthy();
  expect(ipc.syncFolders).not.toHaveBeenCalled();
  fireEvent.click(within(confirm).getByRole("button", { name: "Hủy" }));
  expect((await no.reply()).value).toBe(false);
  expect(ipc.syncFolders).not.toHaveBeenCalled();

  const yes = await ask({ type: "copy", to: "right", rels: ["moi.txt"] });
  fireEvent.click(within(await screen.findByRole("dialog", { name: "Chép sang phải 1 ▶" })).getByRole("button", { name: "Sao chép" }));
  expect((await yes.reply()).value).toBe(true);
  expect(ipc.syncFolders).toHaveBeenCalledWith("C:\\x\\0", "C:\\x\\1", ["moi.txt"]);
  expect(await screen.findByText("Đã chép 1 mục")).toBeTruthy();

  await send({ type: "close" });
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "So sánh" })).toBeNull());
  expect(ipc.compareStop).toHaveBeenCalled();
});

it("lần so đã bị thay không ghi đè danh sách của lần mới", async () => {
  const ipc = await start(true);
  fireEvent.click(screen.getByText("a.txt"));
  fireEvent.click(screen.getByText("b.txt"), { ctrlKey: true });
  await menu("b.txt", "So sánh hai mục đang chọn");
  const { ask, reply } = await page();
  let finish!: (found: { diffs: never[]; complete: boolean }) => void;
  vi.mocked(ipc.compareFolders).mockReturnValueOnce(new Promise((done) => (finish = done)));
  const old = await ask({ type: "list", content: true });
  await reply({ type: "list", content: false });
  finish({ diffs: [], complete: false });
  await old.reply();
  expect((await reply({ type: "read", side: "left", rel: "moi.txt", offset: 0, len: 1 })).type).toBe("data");
});

it("so sánh hai khung mở đúng hai thư mục", async () => {
  const ipc = await start(true);
  fireEvent.keyDown(document.body, { key: "d", ctrlKey: true, shiftKey: true });
  await screen.findByRole("region", { name: "Khung thứ hai" });
  fireEvent.keyDown(document.body, { key: "p", ctrlKey: true, shiftKey: true });
  const box = await screen.findByRole("combobox");
  fireEvent.change(box, { target: { value: "so sanh hai khung" } });
  fireEvent.keyDown(box, { key: "Enter" });
  await screen.findByRole("dialog", { name: "So sánh" });
  await waitFor(() => expect(ipc.comparePair).toHaveBeenCalledWith("C:\\x", "C:\\x"));
});
