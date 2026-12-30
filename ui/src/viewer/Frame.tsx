import { useEffect, useRef, useState } from "react";
import { lang, t, tm } from "../i18n";
import type { Manifest, SfeError, Theme } from "../ipc";
import { useLatest } from "../lib/hooks";
import { type FromViewer, MAX_READ, type Opening, type Request, TIMEOUT_MS, type ToViewer } from "./protocol";

let opens = 0;
const noTheme: Theme = { id: "", name: "", appearance: "light", tokens: {} };

/**
 * Sandboxed extension iframe and the app-side bridge. Extensions cannot choose files: `answer`
 * decides what each request may reach, and returns `undefined` to refuse.
 */
export function Frame({ manifest, page, theme, opening, answer, onFail, onClose, focus }: {
  manifest: Manifest;
  /** Page of `manifest` to show, and how much of a file it may read. */
  page: { entry: string; maxBytes: number };
  theme?: Theme;
  opening: Opening;
  answer(request: Request): Promise<unknown> | undefined;
  onFail(message: string): void;
  onClose?(): void;
  /** Give the page the keyboard once it is ready. */
  focus?: boolean;
}) {
  const [openId] = useState(() => ++opens);
  const [ready, setReady] = useState(false);
  const frame = useRef<HTMLIFrameElement>(null);
  const send = (message: ToViewer, transfer: Transferable[] = []) =>
    frame.current?.contentWindow?.postMessage({ sfe: 1, openId, ...message }, "*", transfer);
  const latest = useLatest({ theme, opening, answer, onFail, onClose });

  useEffect(() => {
    // The timeout only counts viewer time: the clock pauses while the app reads the file (which may be
    // downloading from the cloud). Repeated reads still time out because elapsed time is preserved.
    let left = TIMEOUT_MS;
    let since = 0;
    let working = 0;
    let settled = false;
    let timer: ReturnType<typeof setTimeout>;
    const run = () => {
      since = Date.now();
      timer = setTimeout(() => latest.current.onFail(t("Trình xem không phản hồi.")), left);
    };
    const settle = () => {
      settled = true;
      clearTimeout(timer);
    };
    run();
    const respond = async (request: Request & { req: number }) => {
      const { req } = request;
      const refuse = () => send({ type: "denied", req, message: t("Ngoài phạm vi được đọc.") });
      if (request.type === "read") {
        const { offset, len } = request;
        const allowed = Number.isInteger(offset) && Number.isInteger(len) && offset >= 0 && len > 0 && len <= MAX_READ;
        if (!allowed || offset + len > page.maxBytes) return refuse();
      }
      const work = latest.current.answer(request);
      if (!work) return refuse();
      if (working++ === 0 && !settled) {
        clearTimeout(timer);
        left -= Date.now() - since;
      }
      try {
        const value = await work;
        send({ type: "data", req, value }, value instanceof ArrayBuffer ? [value] : []);
      } catch (error) {
        send({ type: "denied", req, message: tm((error as SfeError).message) });
      } finally {
        if (--working === 0 && !settled) run();
      }
    };
    const receive = (e: MessageEvent) => {
      if (!frame.current || e.source !== frame.current.contentWindow) return;
      const message = e.data as FromViewer;
      if (message?.sfe !== 1 || message.openId !== openId) return;
      if (message.type === "ready") {
        const { theme, opening } = latest.current;
        send({ type: "open", ...opening, maxBytes: page.maxBytes, theme: theme ?? noTheme, lang });
        setReady(true);
        if (focus) frame.current.focus();
      } else if (message.type === "shown") {
        settle();
      } else if (message.type === "close") {
        latest.current.onClose?.();
      } else if (message.type === "fail") {
        settle();
        latest.current.onFail(String(message.message));
      } else if (message.type === "read" || message.type === "list" || message.type === "copy") {
        void respond(message);
      }
    };
    window.addEventListener("message", receive);
    return () => {
      settle();
      window.removeEventListener("message", receive);
    };
  }, []);

  useEffect(() => {
    if (ready && theme) send({ type: "theme", theme });
  }, [ready, theme]);

  return (
    <iframe
      ref={frame}
      title={manifest.name}
      sandbox="allow-scripts"
      src={`http://sfe-ext.localhost/${manifest.id}/${page.entry.split("/").map(encodeURIComponent).join("/")}?openId=${openId}`}
    />
  );
}
