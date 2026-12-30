import { useState } from "react";
import { t, tm } from "../i18n";
import type { FoundFile, Ipc, SfeError, Summary } from "../ipc";
import { joinPath } from "../nav/path";

const READABLE = "txt md csv log json html xml rtf docx xlsx pptx".split(" ");

/** Summary and related files for a text-bearing file. Runs on click since it reads many files. */
export function Insight({ ipc, session, id, ext }: { ipc: Ipc; session: number; id: number; ext: string }) {
  const [summary, setSummary] = useState<Summary>();
  const [related, setRelated] = useState<FoundFile[]>();
  const [busy, setBusy] = useState("");
  const [error, setError] = useState("");
  if (!READABLE.includes(ext.toLowerCase())) return null;
  const run = <T,>(what: string, work: Promise<T>, done: (value: T) => void) => {
    setBusy(what);
    setError("");
    work.then(done, (e: SfeError) => setError(e.message)).finally(() => setBusy(""));
  };
  return (
    <div className="insight">
      <div className="actions">
        <button type="button" className="secondary" disabled={!!busy} onClick={() => run(t("Đang tóm tắt…"), ipc.summarize(session, id), setSummary)}>
          {t("Tóm tắt")}
        </button>
        <button type="button" className="secondary" disabled={!!busy} onClick={() => run(t("Đang tìm…"), ipc.related(session, id), setRelated)}>
          {t("File liên quan")}
        </button>
      </div>
      {busy && <p className="mute">{busy}</p>}
      {error && <p role="alert">{tm(error)}</p>}
      {summary && (
        <>
          <ul>
            {summary.lines.map((line, i) => (
              <li key={i}>{line}</li>
            ))}
          </ul>
          <p className="mute">{t(summary.byModel ? "Do model trên máy viết." : "Trích nguyên câu trong file.")}</p>
        </>
      )}
      {related &&
        (related.length ? (
          <ul aria-label={t("File liên quan")}>
            {related.map((file) => (
              <li key={file.name}>
                <button type="button" title={file.folder} onClick={() => void ipc.openPath(joinPath(file.folder, file.name)).catch((e: SfeError) => setError(e.message))}>
                  {file.name}
                </button>
              </li>
            ))}
          </ul>
        ) : (
          <p className="mute">{t("Không thấy file nào cùng chủ đề trong thư mục này.")}</p>
        ))}
    </div>
  );
}
