import { useEffect, useState } from "react";
import { t, tm } from "../i18n";
import type { Ipc, NewVersion, SfeError } from "../ipc";
import { readStored, writeStored } from "../lib/store";

const KEY = "sfe.updateCheck";
const DAY = 86_400_000;

/** When enabled, checks daily for a new version. Fails silently offline and retries next launch. */
export function UpdatePrompt({ ipc, on }: { ipc: Ipc; on: boolean }) {
  const [found, setFound] = useState<NewVersion | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    const last = readStored(KEY);
    // If the system clock was set back, `last` is in the future: still check.
    if (!on || (typeof last === "number" && Math.abs(Date.now() - last) < DAY)) return;
    void ipc.newerVersion().then((newer) => {
      writeStored(KEY, Date.now());
      setFound(newer);
    }, () => {});
  }, [ipc, on]);
  if (!on || !found) return null;

  // On success the app closes, so the button stays busy until then.
  const install = () => {
    setBusy(true);
    setError(null);
    ipc.installUpdate().catch((e: SfeError) => {
      setError(e.message);
      setBusy(false);
    });
  };
  return (
    <section className="default-prompt" aria-label={t("Báo khi có bản mới")}>
      <p role="status">
        <strong>{t("Đã có SavvyFolder {0}.", found.version)}</strong>
        {found.canInstall && ` ${t(busy ? "Đang tải…" : "SavvyFolder sẽ tải bản mới, cài rồi mở lại.")}`}
      </p>
      {found.canInstall && (
        <button type="button" className="primary" disabled={busy} onClick={install}>
          {t("Cập nhật")}
        </button>
      )}
      <button type="button" className={found.canInstall ? "secondary" : "primary"} onClick={() => void ipc.openHomePage()}>
        savvyfolder.com
      </button>
      <button type="button" className="secondary" aria-label={t("Đóng thông báo")} disabled={busy} onClick={() => setFound(null)}>
        {t("Đóng")}
      </button>
      {error && (
        <p role="alert" className="warn">
          {tm(error)}
        </p>
      )}
    </section>
  );
}
