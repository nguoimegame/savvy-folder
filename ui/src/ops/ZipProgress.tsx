import { useEffect, useState } from "react";
import type { Ipc } from "../ipc";

/** Tiến độ nén, giải nén và nút Hủy. Lệnh xong nhanh thì không kịp hiện. */
export function ZipProgress({ ipc }: { ipc: Ipc }) {
  const [now, setNow] = useState<{ done: number; total: number } | null>(null);
  useEffect(() => {
    let stale = false;
    const timer = setInterval(() => void ipc.zipProgress().then((p) => !stale && setNow(p), () => {}), 300);
    return () => {
      stale = true;
      clearInterval(timer);
    };
  }, [ipc]);
  if (!now) return null;
  const percent = now.total ? Math.min(100, Math.round((now.done / now.total) * 100)) : undefined;
  return (
    <span className="zip-progress">
      <progress max={100} value={percent} aria-label="Tiến độ nén, giải nén" />
      <button type="button" className="undo" onClick={() => void ipc.zipCancel().catch(() => {})}>
        Hủy
      </button>
    </span>
  );
}
