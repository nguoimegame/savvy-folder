// Thư viện cho trình xem của SavvyFolder. Xem docs/extending/viewer.md.
const CHUNK = 4 * 1024 * 1024;

export function decodeText(bytes, truncated) {
  if (bytes[0] === 0xff && bytes[1] === 0xfe) return new TextDecoder("utf-16le").decode(bytes);
  if (bytes[0] === 0xfe && bytes[1] === 0xff) return new TextDecoder("utf-16be").decode(bytes);
  try {
    // Với file bị cắt, `stream` bỏ qua chữ dở dang ở cuối thay vì coi cả file không phải UTF-8.
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes, { stream: truncated });
  } catch {
    return new TextDecoder("windows-1258").decode(bytes);
  }
}

export function sfeViewer(viewer) {
  const openId = Number(new URLSearchParams(location.search).get("openId"));
  const post = (message) => parent.postMessage({ sfe: 1, openId, ...message }, "*");
  const waiting = new Map();
  let requests = 0;
  let maxBytes = 0;

  const ask = (offset, len) =>
    new Promise((resolve, reject) => {
      const req = ++requests;
      waiting.set(req, { resolve, reject });
      post({ type: "read", req, offset, len });
    });

  function context(file) {
    const limit = Math.min(file.size, maxBytes);
    const read = async (offset, len) => {
      const end = Math.min(offset + len, limit);
      const out = new Uint8Array(Math.max(0, end - offset));
      let at = 0;
      while (at < out.length) {
        const part = new Uint8Array(await ask(offset + at, Math.min(CHUNK, out.length - at)));
        if (!part.length) break; // file đã ngắn lại
        out.set(part, at);
        at += part.length;
      }
      return out.subarray(0, at);
    };
    const readAll = () => read(0, limit);
    return { read, readAll, text: async () => decodeText(await readAll(), file.size > limit) };
  }

  let theme;
  let known; // theme mà trình xem đã biết
  let opened = false;

  function paint(next) {
    theme = next;
    for (const [token, value] of Object.entries(next.tokens)) document.documentElement.style.setProperty(`--sfe-${token}`, value);
    document.documentElement.style.colorScheme = next.appearance;
  }

  // `theme()` chỉ được gọi sau khi `open()` xong, và chỉ khi màu thật sự khác.
  function tell() {
    const now = JSON.stringify(theme);
    if (!opened || now === known) return;
    known = now;
    viewer.theme?.(theme);
  }

  addEventListener("message", async (e) => {
    const message = e.data;
    if (e.source !== parent || message?.sfe !== 1 || message.openId !== openId) return;
    if (message.type === "data" || message.type === "denied") {
      const request = waiting.get(message.req);
      waiting.delete(message.req);
      if (message.type === "data") request?.resolve(message.bytes);
      else request?.reject(new Error(message.message));
    } else if (message.type === "theme") {
      paint(message.theme);
      tell();
    } else if (message.type === "open") {
      try {
        maxBytes = message.maxBytes;
        paint(message.theme);
        known = JSON.stringify(message.theme);
        document.documentElement.lang = message.lang;
        await viewer.open(message.file, { ...context(message.file), theme: message.theme, lang: message.lang });
        post({ type: "shown" });
        opened = true;
        tell();
      } catch (error) {
        post({ type: "fail", message: error.message || "Không xem được file này." });
      }
    }
  });
  post({ type: "ready" });
}
