import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import type { Manifest, Row, Theme } from "../ipc";
import { fakeIpc } from "../listing/fakeIpc";
import { ViewerHost } from "./ViewerHost";

const theme: Theme = { id: "light", name: "Sáng", appearance: "light", tokens: { ink: "#111111" } };
const manifest: Manifest = { api: 1, id: "text", name: "Văn bản", version: "1", entry: "index.html", extensions: ["txt"], maxBytes: 100 };
const file = (over: Partial<Row> = {}): Row => ({ id: 3, name: "a.txt", ext: "txt", kind: "file", size: 10, modifiedMs: 0, cloudOnly: false, ...over });

afterEach(() => void vi.useRealTimers());

function setup(row = file(), viewer: Manifest | null = manifest) {
  const ipc = fakeIpc([]);
  ipc.viewerFor = async () => viewer;
  const readRange = vi.fn(async (_s: number, _i: number, _o: number, len: number) => new ArrayBuffer(len));
  ipc.readRange = readRange;
  const view = render(<ViewerHost ipc={ipc} session={1} row={row} theme={theme} />);
  return { ipc, readRange, view };
}

/** Wait for the iframe to appear, returning it along with helpers to mock the viewer. */
async function open() {
  const frame = await screen.findByTitle<HTMLIFrameElement>("Văn bản");
  // Message listener is attached in an effect and may run after the iframe is in the DOM.
  await act(async () => {});
  const openId = Number(new URL(frame.src).searchParams.get("openId"));
  const sent = vi.spyOn(frame.contentWindow!, "postMessage");
  const say = async (data: object, source: MessageEventSource | null = frame.contentWindow) => {
    await act(async () => void window.dispatchEvent(new MessageEvent("message", { data: { sfe: 1, openId, ...data }, source })));
  };
  const messages = () => sent.mock.calls.map((c) => c[0] as { type: string; req?: number; message?: string });
  return { frame, openId, say, messages };
}
const read = { type: "read", req: 1, offset: 0, len: 10 };

it("chạy trong iframe chỉ được chạy script", async () => {
  setup();
  const { frame } = await open();
  expect(frame.getAttribute("sandbox")).toBe("allow-scripts");
  expect(frame.src).toMatch(/^http:\/\/sfe-ext\.localhost\/text\/index\.html\?openId=\d+$/);
});

it("gửi file và theme khi trình xem sẵn sàng, rồi trả dữ liệu khi được hỏi", async () => {
  const { readRange } = setup();
  const { say, messages, openId } = await open();
  await say({ type: "ready" });
  expect(messages()[0]).toEqual({ sfe: 1, openId, type: "open", file: { name: "a.txt", ext: "txt", size: 10 }, maxBytes: 100, theme, lang: "vi" });
  await say(read);
  expect(readRange).toHaveBeenCalledExactlyOnceWith(1, 3, 0, 10);
  expect(messages().at(-1)).toMatchObject({ type: "data", req: 1 });
});

it("bỏ tin từ cửa sổ khác", async () => {
  const { readRange } = setup();
  const { say } = await open();
  await say(read, window);
  expect(readRange).not.toHaveBeenCalled();
});

it("bỏ tin của file trước", async () => {
  const { readRange } = setup();
  const { say, openId } = await open();
  await say({ ...read, openId: openId - 1 });
  expect(readRange).not.toHaveBeenCalled();
});

it("từ chối đọc quá maxBytes", async () => {
  const { readRange } = setup();
  const { say, messages } = await open();
  for (const bad of [{ offset: 90, len: 20 }, { offset: -1, len: 5 }, { offset: 0.5, len: 5 }, { offset: 0, len: 5_000_000 }]) {
    await say({ ...read, ...bad });
    expect(messages().at(-1)).toMatchObject({ type: "denied", req: 1 });
  }
  expect(readRange).not.toHaveBeenCalled();
});

it("báo treo sau 5 giây, bấm Thử lại thì mở lại", async () => {
  vi.useFakeTimers();
  setup();
  await act(async () => {});
  const first = screen.getByTitle<HTMLIFrameElement>("Văn bản").src;
  await act(async () => void vi.advanceTimersByTime(5000));
  expect(screen.getByText("Trình xem không phản hồi.")).toBeTruthy();
  expect(screen.queryByTitle("Văn bản")).toBeNull();
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: "Thử lại" })));
  expect(screen.getByTitle<HTMLIFrameElement>("Văn bản").src).not.toBe(first);
});

it("vẽ xong kịp thì không báo treo", async () => {
  vi.useFakeTimers();
  setup();
  await act(async () => {});
  const frame = screen.getByTitle<HTMLIFrameElement>("Văn bản");
  const openId = Number(new URL(frame.src).searchParams.get("openId"));
  await act(async () => void window.dispatchEvent(new MessageEvent("message", { data: { sfe: 1, openId, type: "shown" }, source: frame.contentWindow })));
  await act(async () => void vi.advanceTimersByTime(6000));
  expect(screen.queryByText("Trình xem không phản hồi.")).toBeNull();
});

it("không tự tải file đám mây", async () => {
  const { readRange } = setup(file({ cloudOnly: true }));
  const button = await screen.findByRole("button", { name: "Tải về để xem" });
  expect(screen.queryByTitle("Văn bản")).toBeNull();
  expect(readRange).not.toHaveBeenCalled();
  fireEvent.click(button);
  expect(await screen.findByTitle("Văn bản")).toBeTruthy();
});

it("không có trình xem thì nói rõ đuôi file", async () => {
  setup(file({ name: "b.xyz", ext: "xyz" }), null);
  expect(await screen.findByText("Chưa có trình xem cho file .xyz")).toBeTruthy();
});

it("file lớn hơn maxBytes thì nói đang hiện bao nhiêu", async () => {
  setup(file({ size: 5000 }), { ...manifest, maxBytes: 2048 });
  expect(await screen.findByText("Đang hiện 2,0 KB đầu")).toBeTruthy();
});

it("hiện lỗi do trình xem báo", async () => {
  setup();
  const { say } = await open();
  await say({ type: "fail", message: "File hỏng" });
  expect(screen.getByText("File hỏng")).toBeTruthy();
});

/** Same as `open`, using fake timers. */
async function openFrozen(readRange: (len: number) => Promise<ArrayBuffer>) {
  vi.useFakeTimers();
  const { ipc } = setup();
  ipc.readRange = (_s, _i, _o, len) => readRange(len);
  await act(async () => {});
  const frame = screen.getByTitle<HTMLIFrameElement>("Văn bản");
  const openId = Number(new URL(frame.src).searchParams.get("openId"));
  const say = (data: object) =>
    act(async () => void window.dispatchEvent(new MessageEvent("message", { data: { sfe: 1, openId, ...data }, source: frame.contentWindow })));
  const pass = (ms: number) => act(async () => void (await vi.advanceTimersByTimeAsync(ms)));
  await say({ type: "ready" });
  return { say, pass };
}
const hung = () => screen.queryByText("Trình xem không phản hồi.") !== null;
const after = (ms: number) => (len: number) => new Promise<ArrayBuffer>((done) => setTimeout(() => done(new ArrayBuffer(len)), ms));

it("chờ app tải file thì không tính vào hạn của trình xem", async () => {
  const { say, pass } = await openFrozen(after(20_000));
  await say(read);
  await pass(19_000);
  expect(hung()).toBe(false);
  await pass(1_500); // data arrived; the viewer gets the full remaining timeout
  expect(hung()).toBe(false);
  await pass(5_000);
  expect(hung()).toBe(true);
});

it("trình xem đọc đi đọc lại mãi vẫn bị báo treo", async () => {
  const { say, pass } = await openFrozen(after(100));
  for (let i = 0; i < 8 && !hung(); i++) {
    await say({ ...read, req: i });
    await pass(1_000);
  }
  expect(hung()).toBe(true);
});
