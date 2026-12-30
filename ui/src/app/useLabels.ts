import { useEffect, useState } from "react";
import type { Ipc } from "../ipc";
import { labelKey } from "../ops/labels";
import type { Explorer } from "./useExplorer";

/** File color labels. */
export function useLabels(ipc: Ipc, { rows, selected, path, failed }: Explorer) {
  const [labels, setLabels] = useState<Record<string, string>>({});
  const read = () => void ipc.labels().then(setLabels, () => {});
  // Reload on folder change: a renamed file's label moves with it.
  useEffect(read, [ipc, path, rows.session]);
  return {
    of: (row: { folder?: string | null; name: string }): string | undefined =>
      labels[labelKey([path.replace(/\\+$/, ""), row.folder, row.name].filter(Boolean).join("\\"))],
    /** Set label for selected items; `null` removes the label. */
    set(color: string | null) {
      if (rows.session === undefined || !selected.size) return;
      ipc.setLabels(rows.session, [...selected], color).then(read, failed);
    },
  };
}
