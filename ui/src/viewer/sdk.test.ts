import { expect, it, vi } from "vitest";
import { sfeViewer } from "../../../extensions/_sdk/sfe-viewer.js";

const light = { appearance: "light", tokens: { ink: "#111111" } };
const dark = { appearance: "dark", tokens: { ink: "#eeeeee" } };
const tick = () => new Promise((done) => setTimeout(done));

it("theme() chỉ được gọi sau open() và chỉ khi theme thật sự đổi", async () => {
  const calls: string[] = [];
  let finish = () => {};
  sfeViewer({
    open: (_file: unknown, ctx: { theme: { appearance: string } }) => {
      calls.push(`open ${ctx.theme.appearance}`);
      return new Promise<void>((done) => (finish = done));
    },
    theme: (theme: { appearance: string }) => calls.push(`theme ${theme.appearance}`),
  });
  const send = async (data: object) => {
    window.dispatchEvent(new MessageEvent("message", { data: { sfe: 1, openId: 0, ...data }, source: window }));
    await tick();
  };
  const post = vi.spyOn(window, "postMessage");
  await send({ type: "open", file: { name: "a", ext: "txt", size: 0 }, maxBytes: 1, theme: light, lang: "vi" });
  await send({ type: "theme", theme: light });
  await send({ type: "theme", theme: dark }); // changed while open() is still running
  expect(calls).toEqual(["open light"]);
  finish();
  await tick();
  await send({ type: "theme", theme: dark });
  await send({ type: "theme", theme: light });
  expect(calls).toEqual(["open light", "theme dark", "theme light"]);
  expect(document.documentElement.style.getPropertyValue("--sfe-ink")).toBe("#111111");
  post.mockRestore();
});
