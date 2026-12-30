import { useEffect, useRef, useState } from "react";
import { lang, t, tm } from "../i18n";
import type { Ipc, Manifest, Row, SfeError, Theme } from "../ipc";
import { CloudGate } from "../details/CloudGate";
import { useLatest } from "../lib/hooks";
import { formatSize } from "../listing/format";
import { type FromViewer, MAX_READ, TIMEOUT_MS, type ToViewer } from "./protocol";

interface Props {
  ipc: Ipc;
  session: number;
  row: Row;
  theme?: Theme;
}

/** Viewer for a single file. Switching files resets all state. */
export function ViewerHost(props: Props) {
  return <Viewer key={`${props.session}:${props.row.id}`} {...props} />;
}

function Viewer({ ipc, session, row, theme }: Props) {
  const [manifest, setManifest] = useState<Manifest | null>();
  const [attempt, setAttempt] = useState(0);
  const [failure, setFailure] = useState("");

  useEffect(() => void ipc.viewerFor(row.ext).then(setManifest), [ipc, row.ext]);

  if (manifest === undefined) return null;
  if (manifest === null)
    return <p className="mute">{row.ext ? t("Chưa có trình xem cho file .{0}", row.ext) : t("Chưa có trình xem cho file không có đuôi")}</p>;
  return (
    <CloudGate row={row}>
      {failure ? (
        <div className="viewer-failed">
          <p>{tm(failure)}</p>
          <button
            type="button"
            className="primary"
            onClick={() => {
              setFailure("");
              setAttempt((n) => n + 1);
            }}
          >
            {t("Thử lại")}
          </button>
        </div>
      ) : (
        <div className="viewer">
          {row.size !== null && row.size > manifest.maxBytes && <p className="mute">{t("Đang hiện {0} đầu", formatSize(manifest.maxBytes))}</p>}
          <Frame key={attempt} ipc={ipc} session={session} row={row} theme={theme} manifest={manifest} onFail={setFailure} />
        </div>
      )}
    </CloudGate>
  );
}

let opens = 0;
const noTheme: Theme = { id: "", name: "", appearance: "light", tokens: {} };

/**
 * Sandboxed extension iframe and the app-side bridge. Extensions cannot choose files: they can
 * only read the currently open file.
 */
function Frame({ ipc, session, row, theme, manifest, onFail }: Props & { manifest: Manifest; onFail(message: string): void }) {
  const [openId] = useState(() => ++opens);
  const [ready, setReady] = useState(false);
  const frame = useRef<HTMLIFrameElement>(null);
  const send = (message: ToViewer, transfer: Transferable[] = []) =>
    frame.current?.contentWindow?.postMessage({ sfe: 1, openId, ...message }, "*", transfer);
  const latest = useLatest(theme);

  useEffect(() => {
    // The timeout only counts viewer time: the clock pauses while the app reads the file (which may be
    // downloading from the cloud). Repeated reads still time out because elapsed time is preserved.
    let left = TIMEOUT_MS;
    let since = 0;
    let reading = 0;
    let settled = false;
    let timer: ReturnType<typeof setTimeout>;
    const run = () => {
      since = Date.now();
      timer = setTimeout(() => onFail(t("Trình xem không phản hồi.")), left);
    };
    const settle = () => {
      settled = true;
      clearTimeout(timer);
    };
    run();
    const receive = async (e: MessageEvent) => {
      if (!frame.current || e.source !== frame.current.contentWindow) return;
      const message = e.data as FromViewer;
      if (message?.sfe !== 1 || message.openId !== openId) return;
      if (message.type === "ready") {
        const file = { name: row.name, ext: row.ext, size: row.size ?? 0 };
        send({ type: "open", file, maxBytes: manifest.maxBytes, theme: latest.current ?? noTheme, lang });
        setReady(true);
      } else if (message.type === "shown") {
        settle();
      } else if (message.type === "fail") {
        settle();
        onFail(String(message.message));
      } else if (message.type === "read") {
        const { req, offset, len } = message;
        const allowed = Number.isInteger(offset) && Number.isInteger(len) && offset >= 0 && len > 0 && len <= MAX_READ;
        if (!allowed || offset + len > manifest.maxBytes) return send({ type: "denied", req, message: t("Ngoài phạm vi được đọc.") });
        if (reading++ === 0 && !settled) {
          clearTimeout(timer);
          left -= Date.now() - since;
        }
        try {
          const bytes = await ipc.readRange(session, row.id, offset, len);
          send({ type: "data", req, bytes }, [bytes]);
        } catch (error) {
          send({ type: "denied", req, message: tm((error as SfeError).message) });
        } finally {
          if (--reading === 0 && !settled) run();
        }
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
      src={`http://sfe-ext.localhost/${manifest.id}/${manifest.entry.split("/").map(encodeURIComponent).join("/")}?openId=${openId}`}
    />
  );
}
