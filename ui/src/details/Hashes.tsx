import { useState } from "react";
import { t, tm } from "../i18n";
import type { Ipc, SfeError } from "../ipc";

/** File checksums and an input to paste a published hash for comparison. */
export function Hashes({ ipc, session, id }: { ipc: Ipc; session: number; id: number }) {
  const [hashes, setHashes] = useState<{ md5: string; sha256: string }>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [expected, setExpected] = useState("");
  const compute = () => {
    setBusy(true);
    setError("");
    ipc.fileHashes(session, id).then(setHashes, (e: SfeError) => setError(e.message)).finally(() => setBusy(false));
  };
  const wanted = expected.trim().toLowerCase();
  return (
    <div className="insight">
      {!hashes && (
        <div className="actions">
          <button type="button" className="secondary" disabled={busy} onClick={compute}>
            {t(busy ? "Đang tính…" : "Mã băm")}
          </button>
        </div>
      )}
      {error && <p role="alert">{tm(error)}</p>}
      {hashes && (
        <>
          <dl className="hashes">
            <dt>MD5</dt>
            <dd>{hashes.md5}</dd>
            <dt>SHA-256</dt>
            <dd>{hashes.sha256}</dd>
          </dl>
          <input aria-label={t("Mã để so")} placeholder={t("Dán mã để so")} value={expected} onChange={(e) => setExpected(e.target.value)} />
          {wanted && <p role="status">{t(wanted === hashes.md5 || wanted === hashes.sha256 ? "Khớp." : "Không khớp.")}</p>}
        </>
      )}
    </div>
  );
}
