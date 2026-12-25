import { useEffect, useRef, useState } from "react";
import type { Ipc, Manifest, Row, SfeError, Theme } from "../ipc";
import { formatSize } from "../listing/format";
import { type FromViewer, MAX_READ, TIMEOUT_MS } from "./protocol";

interface Props {
  ipc: Ipc;
  session: number;
  row: Row;
  theme?: Theme;
}

/** Khung xem một file. Đổi file thì mọi trạng thái bắt đầu lại. */
export function ViewerHost(props: Props) {
  return <Viewer key={`${props.session}:${props.row.id}`} {...props} />;
}

function Viewer({ ipc, session, row, theme }: Props) {
  const [manifest, setManifest] = useState<Manifest | null>();
  const [download, setDownload] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const [failure, setFailure] = useState("");

  useEffect(() => void ipc.viewerFor(row.ext).then(setManifest), [ipc, row.ext]);

  if (manifest === undefined) return null;
  if (manifest === null) return <p className="mute">Chưa có trình xem cho file {row.ext ? `.${row.ext}` : "không có đuôi"}</p>;
  // Đọc file chỉ có trên đám mây sẽ tải nó về, nên phải được người dùng đồng ý.
  if (row.cloudOnly && !download)
    return (
      <button type="button" className="primary" onClick={() => setDownload(true)}>
        Tải về để xem
      </button>
    );
  if (failure)
    return (
      <div className="viewer-failed">
        <p>{failure}</p>
        <button
          type="button"
          className="primary"
          onClick={() => {
            setFailure("");
            setAttempt((n) => n + 1);
          }}
        >
          Thử lại
        </button>
      </div>
    );
  return (
    <div className="viewer">
      {row.size !== null && row.size > manifest.maxBytes && <p className="mute">Đang hiện {formatSize(manifest.maxBytes)} đầu</p>}
      <Frame key={attempt} ipc={ipc} session={session} row={row} theme={theme} manifest={manifest} onFail={setFailure} />
    </div>
  );
}

let opens = 0;
const noTheme: Theme = { id: "", name: "", appearance: "light", tokens: {} };

/** Iframe cách ly của extension và đầu dây phía app. Extension không chọn được file: chỉ đọc file đang mở. */
function Frame({ ipc, session, row, theme, manifest, onFail }: Props & { manifest: Manifest; onFail(message: string): void }) {
  const [openId] = useState(() => ++opens);
  const [ready, setReady] = useState(false);
  const frame = useRef<HTMLIFrameElement>(null);
  const send = (message: object, transfer: Transferable[] = []) =>
    frame.current?.contentWindow?.postMessage({ sfe: 1, openId, ...message }, "*", transfer);
  const latest = useRef(theme);
  latest.current = theme;

  useEffect(() => {
    // Hạn chỉ tính thời gian của trình xem: lúc app đang đọc file (có thể đang tải từ
    // đám mây) thì đồng hồ dừng. Đọc đi đọc lại mãi vẫn hết hạn, vì phần đã dùng được giữ.
    let left = TIMEOUT_MS;
    let since = 0;
    let reading = 0;
    let settled = false;
    let timer: ReturnType<typeof setTimeout>;
    const run = () => {
      since = Date.now();
      timer = setTimeout(() => onFail("Trình xem không phản hồi."), left);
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
        send({ type: "open", file, maxBytes: manifest.maxBytes, theme: latest.current ?? noTheme });
        setReady(true);
      } else if (message.type === "shown") {
        settle();
      } else if (message.type === "fail") {
        settle();
        onFail(String(message.message));
      } else if (message.type === "read") {
        const { req, offset, len } = message;
        const allowed = Number.isInteger(offset) && Number.isInteger(len) && offset >= 0 && len > 0 && len <= MAX_READ;
        if (!allowed || offset + len > manifest.maxBytes) return send({ type: "denied", req, message: "Ngoài phạm vi được đọc." });
        if (reading++ === 0 && !settled) {
          clearTimeout(timer);
          left -= Date.now() - since;
        }
        try {
          const bytes = await ipc.readRange(session, row.id, offset, len);
          send({ type: "data", req, bytes }, [bytes]);
        } catch (error) {
          send({ type: "denied", req, message: (error as SfeError).message });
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
