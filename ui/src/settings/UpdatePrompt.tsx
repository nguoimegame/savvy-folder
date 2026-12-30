import { useEffect, useState } from "react";
import { t, tm } from "../i18n";
import type { Ipc, NewVersion, SfeError } from "../ipc";
import { readStored, writeStored } from "../lib/store";
import { ConfirmDialog } from "../ops/ConfirmDialog";

const KEY = "sfe.updateCheck";
const DAY = 86_400_000;

/** When enabled, checks daily for a new version. Fails silently offline and retries next launch. */
export function UpdatePrompt({ ipc, on, onUpdating }: { ipc: Ipc; on: boolean; onUpdating: (on: boolean) => void }) {
  const [found, setFound] = useState<NewVersion | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  /** Why the user must agree to close open websites first. */
  const [asking, setAsking] = useState<string | null>(null);
  useEffect(() => {
    const last = readStored(KEY);
    // If the system clock was set back, `last` is in the future: still check.
    if (!on || (typeof last === "number" && Math.abs(Date.now() - last) < DAY)) return;
    void ipc.newerVersion().then((newer) => {
      writeStored(KEY, Date.now());
      setFound(newer);
    }, () => {});
  }, [ipc, on]);
  // Turning the setting off hides the notice, so it must not keep installing out of sight.
  useEffect(() => {
    if (!on && busy) void ipc.cancelUpdate().catch(() => {});
  }, [ipc, on, busy]);
  if (!on || !found) return null;

  // On success the app closes, so the button stays busy until then.
  const install = (closePages = false) => {
    setBusy(true);
    setError(null);
    onUpdating(true);
    ipc.installUpdate(closePages).catch((e: SfeError) => {
      if (e.code === "pagesOpen") setAsking(e.message);
      else setError(e.message);
      setBusy(false);
      onUpdating(false);
    });
  };
  return (
    <section className="default-prompt" aria-label={t("Báo khi có bản mới")}>
      <p role="status">
        <strong>{t("Đã có SavvyFolder {0}.", found.version)}</strong>
        {found.canInstall && ` ${t(busy ? "Đang tải…" : "SavvyFolder sẽ tải bản mới, cài rồi mở lại.")}`}
      </p>
      {found.canInstall && (
        <button type="button" className="primary" disabled={busy} onClick={() => install()}>
          {t("Cập nhật")}
        </button>
      )}
      <button type="button" className={found.canInstall ? "secondary" : "primary"} onClick={() => void ipc.openHomePage()}>
        savvyfolder.com
      </button>
      {busy ? (
        <button type="button" className="secondary" onClick={() => void ipc.cancelUpdate().catch(() => {})}>
          {t("Hủy")}
        </button>
      ) : (
        <button type="button" className="secondary" aria-label={t("Đóng thông báo")} onClick={() => setFound(null)}>
          {t("Đóng")}
        </button>
      )}
      {error && (
        <p role="alert" className="warn">
          {tm(error)}
        </p>
      )}
      {asking && (
        <ConfirmDialog
          title={t("Cập nhật")}
          text={tm(asking)}
          action={t("Cập nhật")}
          onConfirm={() => {
            setAsking(null);
            install(true);
          }}
          onClose={() => setAsking(null)}
        />
      )}
    </section>
  );
}
