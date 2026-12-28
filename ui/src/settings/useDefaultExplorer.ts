import { useCallback, useEffect, useState } from "react";
import type { Ipc } from "../ipc";

export interface DefaultExplorer {
  /** `undefined` khi chưa biết hoặc không đọc được: lúc đó không nhắc gì. */
  on?: boolean;
  busy: boolean;
  error: string;
  /** Đổi cài đặt Windows của người dùng hiện tại, nên chỉ gọi khi họ bấm. Trả về đã đổi được chưa. */
  change(on: boolean): Promise<boolean>;
}

/** Một trạng thái chung cho lời nhắc và bảng Cài đặt, để hai nơi không nói khác nhau. */
export function useDefaultExplorer(ipc: Ipc): DefaultExplorer {
  const [on, setOn] = useState<boolean>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => void ipc.isDefaultExplorer().then(setOn, () => {}), [ipc]);
  const change = useCallback(
    async (next: boolean) => {
      setError("");
      setBusy(true);
      try {
        await ipc.setDefaultExplorer(next);
        setOn(next);
        return true;
      } catch (failed) {
        setError((failed as { message: string }).message);
        return false;
      } finally {
        setBusy(false);
      }
    },
    [ipc],
  );
  return { on, busy, error, change };
}
