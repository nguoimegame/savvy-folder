import { useEffect, useState } from "react";
import { t } from "../i18n";
import type { Ipc } from "../ipc";
import { readStored, writeStored } from "../lib/store";

const KEY = "sfe.updateCheck";
const DAY = 86_400_000;

/** When enabled, checks daily for a new version. Fails silently offline and retries next launch. */
export function UpdatePrompt({ ipc, on }: { ipc: Ipc; on: boolean }) {
  const [version, setVersion] = useState<string | null>(null);
  useEffect(() => {
    const last = readStored(KEY);
    // If the system clock was set back, `last` is in the future: still check.
    if (!on || (typeof last === "number" && Math.abs(Date.now() - last) < DAY)) return;
    void ipc.newerVersion().then((found) => {
      writeStored(KEY, Date.now());
      setVersion(found);
    }, () => {});
  }, [ipc, on]);
  if (!on || !version) return null;
  return (
    <section className="default-prompt" aria-label={t("Báo khi có bản mới")}>
      <p role="status">
        <strong>{t("Đã có SavvyFolder {0}.", version)}</strong>
      </p>
      <button type="button" className="primary" onClick={() => void ipc.openHomePage()}>
        savvyfolder.com
      </button>
      <button type="button" className="secondary" aria-label={t("Đóng thông báo")} onClick={() => setVersion(null)}>
        {t("Đóng")}
      </button>
    </section>
  );
}
