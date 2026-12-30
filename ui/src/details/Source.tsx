import { useState } from "react";
import { t, tm } from "../i18n";
import type { Ipc, SfeError } from "../ipc";
import { useLoaded } from "../lib/hooks";
import { joinPath } from "../nav/path";

/** Where this file was downloaded from, if recorded by the browser. Shown as text, never opened. */
export function Source({ ipc, session, id }: { ipc: Ipc; session: number; id: number }) {
  const found = useLoaded(() => ipc.fileSource(session, id), [ipc, session, id]).value;
  const [same, setSame] = useState<{ name: string; folder: string }[]>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  if (!found) return null;
  const failed = (e: SfeError) => setError(e.message);
  return (
    <div className="insight">
      <p>{t("Tải từ {0}", found.site)}</p>
      <p className="mute" style={{ overflowWrap: "anywhere", userSelect: "text" }}>
        {found.url}
      </p>
      <div className="actions">
        <button
          type="button"
          className="secondary"
          disabled={busy}
          onClick={() => {
            setBusy(true);
            setError("");
            void ipc.sameSource(session, id).then(setSame, failed).finally(() => setBusy(false));
          }}
        >
          {t("File cùng nguồn")}
        </button>
      </div>
      {error && <p role="alert">{tm(error)}</p>}
      {same &&
        (same.length ? (
          <ul aria-label={t("File cùng nguồn")}>
            {same.map((file) => (
              <li key={file.name}>
                <button type="button" title={file.folder} onClick={() => {
                  setError("");
                  void ipc.openPath(joinPath(file.folder, file.name)).catch(failed);
                }}>
                  {file.name}
                </button>
              </li>
            ))}
          </ul>
        ) : (
          <p className="mute">{t("Không có file nào khác trong thư mục này tải từ đó.")}</p>
        ))}
    </div>
  );
}
