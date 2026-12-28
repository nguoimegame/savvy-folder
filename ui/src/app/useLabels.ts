import { useEffect, useState } from "react";
import type { Ipc } from "../ipc";
import { labelKey } from "../ops/labels";
import type { Explorer } from "./useExplorer";

/** Nhãn màu của file. */
export function useLabels(ipc: Ipc, { rows, selected, path, failed }: Explorer) {
  const [labels, setLabels] = useState<Record<string, string>>({});
  const read = () => void ipc.labels().then(setLabels, () => {});
  // Đọc lại khi đổi thư mục: nhãn của file vừa đổi tên đi theo nó.
  useEffect(read, [ipc, path, rows.session]);
  return {
    of: (row: { folder?: string | null; name: string }): string | undefined =>
      labels[labelKey([path.replace(/\\+$/, ""), row.folder, row.name].filter(Boolean).join("\\"))],
    /** Đặt nhãn cho các mục đang chọn; `null` là bỏ nhãn. */
    set(color: string | null) {
      if (rows.session === undefined || !selected.size) return;
      ipc.setLabels(rows.session, [...selected], color).then(read, failed);
    },
  };
}
