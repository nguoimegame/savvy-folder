import { useEffect, useState } from "react";
import type { Ipc, Row, SfeError } from "../ipc";

const VIDEO = ["mp4", "m4v", "mov", "webm", "mkv"];
const AUDIO = ["mp3", "m4a", "aac", "wav", "flac", "ogg", "opus"];
const OFFICE = ["docx", "xlsx", "pptx"];
/** Bấm phải cũng chọn file: nạp PDF đúng lúc menu đang vẽ làm menu hiện chậm gấp đôi. */
const PDF_WAIT_MS = 100;

/** File mà khung chi tiết tự xem được, không qua extension. */
export const builtIn = (ext: string) => [...VIDEO, ...AUDIO, ...OFFICE, "pdf"].includes(ext.toLowerCase());

export function Media({ ipc, session, row }: { ipc: Ipc; session: number; row: Row }) {
  const [download, setDownload] = useState(false);
  const ext = row.ext.toLowerCase();
  // Đọc file chỉ có trên đám mây sẽ tải nó về, nên phải được người dùng đồng ý.
  if (row.cloudOnly && !download)
    return (
      <button type="button" className="primary" onClick={() => setDownload(true)}>
        Tải về để xem
      </button>
    );
  const src = `http://sfe-file.localhost/${session}/${row.id}`;
  if (OFFICE.includes(ext)) return <Office ipc={ipc} session={session} id={row.id} />;
  return (
    <div className="viewer">
      {VIDEO.includes(ext) ? (
        <video className="media" src={src} controls preload="metadata" />
      ) : AUDIO.includes(ext) ? (
        <audio src={src} controls preload="metadata" />
      ) : (
        <Pdf src={src} />
      )}
    </div>
  );
}

function Pdf({ src }: { src: string }) {
  const [ready, setReady] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setReady(true), PDF_WAIT_MS);
    return () => clearTimeout(timer);
  }, []);
  return <iframe title="Xem PDF" src={ready ? src : undefined} />;
}

function Office({ ipc, session, id }: { ipc: Ipc; session: number; id: number }) {
  const [text, setText] = useState<string>();
  const [error, setError] = useState("");
  useEffect(() => void ipc.officeText(session, id).then(setText, (e: SfeError) => setError(e.message)), [ipc, session, id]);
  if (error) return <p className="mute">{error}</p>;
  if (text === undefined) return null;
  return <div className="viewer">{text.trim() ? <pre className="office">{text}</pre> : <p className="mute">Tài liệu không có chữ để hiện</p>}</div>;
}
