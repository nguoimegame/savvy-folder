import { useEffect, useState } from "react";
import { t, tm } from "../i18n";
import type { Ipc, Row } from "../ipc";
import { useLoaded } from "../lib/hooks";
import { CloudGate } from "./CloudGate";

const VIDEO = ["mp4", "m4v", "mov", "webm", "mkv"];
const AUDIO = ["mp3", "m4a", "aac", "wav", "flac", "ogg", "opus"];
const OFFICE = ["docx", "xlsx", "pptx"];
/** Right-click also selects the file: loading a PDF while the menu opens doubles menu latency. */
const PDF_WAIT_MS = 100;

/** Files the details pane can preview directly without an extension. */
export const builtIn = (ext: string) => [...VIDEO, ...AUDIO, ...OFFICE, "pdf"].includes(ext.toLowerCase());

export function Media({ ipc, session, row }: { ipc: Ipc; session: number; row: Row }) {
  const ext = row.ext.toLowerCase();
  const src = `http://sfe-file.localhost/${session}/${row.id}`;
  return (
    <CloudGate row={row}>
      {OFFICE.includes(ext) ? (
        <Office ipc={ipc} session={session} id={row.id} />
      ) : (
        <div className="viewer">
          {VIDEO.includes(ext) ? (
            <video className="media" src={src} controls preload="metadata" />
          ) : AUDIO.includes(ext) ? (
            <audio src={src} controls preload="metadata" />
          ) : (
            <Pdf src={src} />
          )}
        </div>
      )}
    </CloudGate>
  );
}

function Pdf({ src }: { src: string }) {
  const [ready, setReady] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setReady(true), PDF_WAIT_MS);
    return () => clearTimeout(timer);
  }, []);
  return <iframe title={t("Xem PDF")} src={ready ? src : undefined} />;
}

function Office({ ipc, session, id }: { ipc: Ipc; session: number; id: number }) {
  const { value: text, error } = useLoaded(() => ipc.officeText(session, id), [ipc, session, id]);
  if (error) return <p className="mute">{tm(error)}</p>;
  if (text === undefined) return null;
  return <div className="viewer">{text.trim() ? <pre className="office">{text}</pre> : <p className="mute">{t("Tài liệu không có chữ để hiện")}</p>}</div>;
}
