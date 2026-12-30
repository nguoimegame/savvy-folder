import { t } from "../i18n";
import type { Ipc } from "../ipc";
import { usePolled } from "../lib/hooks";

/** Compress/extract progress and Cancel button. Fast operations finish before this appears. */
export function ZipProgress({ ipc }: { ipc: Ipc }) {
  const now = usePolled(() => ipc.zipProgress(), 300, false);
  if (!now) return null;
  const percent = now.total ? Math.min(100, Math.round((now.done / now.total) * 100)) : undefined;
  return (
    <span className="zip-progress">
      <progress max={100} value={percent} aria-label={t("Tiến độ nén, giải nén")} />
      <button type="button" className="undo" onClick={() => void ipc.zipCancel().catch(() => {})}>
        {t("Hủy")}
      </button>
    </span>
  );
}
