import { t } from "../i18n";
import type { Ipc } from "../ipc";
import { usePolled } from "../lib/hooks";

/** Tiến độ hàng đợi ở thanh trạng thái. Chỉ hỏi khi có đợt đang chép. */
export function QueueStatus({ ipc }: { ipc: Ipc }) {
  const state = usePolled(() => ipc.queueState(), 400, true);
  if (!state) return null;
  const percent = state.total ? Math.floor((state.done / state.total) * 100) : 0;
  return (
    <span className="queue" role="group" aria-label={t("Hàng đợi sao chép")}>
      <progress value={state.done} max={state.total || 1} aria-label={t("Tiến độ sao chép")} />
      {state.waiting > 0 ? t("{0}% · còn {1} đợt chờ", percent, state.waiting) : `${percent}%`}
      <button type="button" className="undo" onClick={() => void ipc.queueControl(!state.paused, false)}>
        {t(state.paused ? "Tiếp tục" : "Tạm dừng")}
      </button>
      <button type="button" className="undo" onClick={() => void ipc.queueControl(null, true)}>
        {t("Hủy")}
      </button>
    </span>
  );
}
