// Library for SavvyFolder viewers. See docs/extending/viewer.md.
const CHUNK = 4 * 1024 * 1024;

export function decodeText(bytes, truncated) {
  if (bytes[0] === 0xff && bytes[1] === 0xfe) return new TextDecoder("utf-16le").decode(bytes);
  if (bytes[0] === 0xfe && bytes[1] === 0xff) return new TextDecoder("utf-16be").decode(bytes);
  try {
    // For truncated files, `stream` drops an incomplete trailing character instead of rejecting the
    // whole file as non-UTF-8.
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes, { stream: truncated });
  } catch {
    return new TextDecoder("windows-1258").decode(bytes);
  }
}

/** Reader for one file; `ask(offset, len)` fetches at most `CHUNK` bytes. */
function reader(size, maxBytes, ask) {
  const limit = Math.min(size, maxBytes);
  const read = async (offset, len) => {
    const end = Math.min(offset + len, limit);
    const out = new Uint8Array(Math.max(0, end - offset));
    let at = 0;
    while (at < out.length) {
      const part = new Uint8Array(await ask(offset + at, Math.min(CHUNK, out.length - at)));
      if (!part.length) break; // file shrank
      out.set(part, at);
      at += part.length;
    }
    return out.subarray(0, at);
  };
  const readAll = () => read(0, limit);
  return { read, readAll, text: async () => decodeText(await readAll(), size > limit) };
}

/** Conversation with the app. `args(message, ask, post)` turns the "open" message into arguments for `page.open`. */
function connect(page, args) {
  const openId = Number(new URLSearchParams(location.search).get("openId"));
  const post = (message) => parent.postMessage({ sfe: 1, openId, ...message }, "*");
  const waiting = new Map();
  let requests = 0;

  const ask = (message) =>
    new Promise((resolve, reject) => {
      const req = ++requests;
      waiting.set(req, { resolve, reject });
      post({ ...message, req });
    });

  let theme;
  let known; // theme already known to the page
  let opened = false;

  function paint(next) {
    theme = next;
    for (const [token, value] of Object.entries(next.tokens)) document.documentElement.style.setProperty(`--sfe-${token}`, value);
    document.documentElement.style.colorScheme = next.appearance;
  }

  // `theme()` is only called after `open()` finishes, and only when colors actually differ.
  function tell() {
    const now = JSON.stringify(theme);
    if (!opened || now === known) return;
    known = now;
    page.theme?.(theme);
  }

  addEventListener("message", async (e) => {
    const message = e.data;
    if (e.source !== parent || message?.sfe !== 1 || message.openId !== openId) return;
    if (message.type === "data" || message.type === "denied") {
      const request = waiting.get(message.req);
      waiting.delete(message.req);
      if (message.type === "data") request?.resolve(message.value);
      else request?.reject(new Error(message.message));
    } else if (message.type === "theme") {
      paint(message.theme);
      tell();
    } else if (message.type === "open") {
      try {
        paint(message.theme);
        known = JSON.stringify(message.theme);
        document.documentElement.lang = message.lang;
        await page.open(...args(message, ask, post));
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

export function sfeViewer(viewer) {
  connect(viewer, ({ file, maxBytes, theme, lang }, ask) => [
    file,
    { ...reader(file.size, maxBytes, (offset, len) => ask({ type: "read", offset, len })), theme, lang },
  ]);
}

/** Page declared under `compare` in the manifest. */
export function sfeCompare(page) {
  connect(page, ({ left, right, maxBytes, theme, lang }, ask, post) => [
    left,
    right,
    {
      file(side, entry) {
        const size = (entry ? entry[`${side}Size`] : { left, right }[side].size) ?? 0;
        const rel = entry?.rel ?? "";
        return { size, ...reader(size, maxBytes, (offset, len) => ask({ type: "read", side, rel, offset, len })) };
      },
      list: ({ content = false } = {}) => ask({ type: "list", content }),
      copy: (to, rels) => ask({ type: "copy", to, rels }),
      close: () => post({ type: "close" }),
      maxBytes,
      theme,
      lang,
    },
  ]);
}
