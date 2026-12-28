import { useEffect, useState } from "react";
import type { Ipc, QueueState } from "../ipc";

/** Tiến độ hàng đợi ở thanh trạng thái. Chỉ hỏi khi có đợt đang chép. */
export function QueueStatus({ ipc }: { ipc: Ipc }) {
  const [state, setState] = useState<QueueState | null>(null);
  useEffect(() => {
    let stale = false;
    const ask = () => ipc.queueState().then((next) => !stale && setState(next), () => {});
    void ask();
    const timer = setInterval(ask, 400);
    return () => {
      stale = true;
      clearInterval(timer);
    };
  }, [ipc]);
  if (!state) return null;
  const percent = state.total ? Math.floor((state.done / state.total) * 100) : 0;
  return (
    <span className="queue" role="group" aria-label="Hàng đợi sao chép">
      <progress value={state.done} max={state.total || 1} aria-label="Tiến độ sao chép" />
      {percent}%{state.waiting > 0 && ` · còn ${state.waiting} đợt chờ`}
      <button type="button" className="undo" onClick={() => void ipc.queueControl(!state.paused, false)}>
        {state.paused ? "Tiếp tục" : "Tạm dừng"}
      </button>
      <button type="button" className="undo" onClick={() => void ipc.queueControl(null, true)}>
        Hủy
      </button>
    </span>
  );
}
