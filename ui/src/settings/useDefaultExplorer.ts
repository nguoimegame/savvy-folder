import { useCallback, useEffect, useState } from "react";
import type { Ipc } from "../ipc";

export interface DefaultExplorer {
  /** `undefined` when unknown or unreadable: do not prompt in that case. */
  on?: boolean;
  busy: boolean;
  error: string;
  /** Changes current-user Windows settings, so call only on user click. Returns whether it succeeded. */
  change(on: boolean): Promise<boolean>;
}

/** Shared state for the prompt and Settings panel so both stay in sync. */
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
