import { type ReactNode, useState } from "react";
import { t } from "../i18n";
import type { Row } from "../ipc";

/** Đọc file chỉ có trên đám mây sẽ tải nó về, nên phải được người dùng đồng ý. */
export function CloudGate({ row, children }: { row: Row; children: ReactNode }) {
  const [download, setDownload] = useState(false);
  if (!row.cloudOnly || download) return children;
  return (
    <button type="button" className="primary" onClick={() => setDownload(true)}>
      {t("Tải về để xem")}
    </button>
  );
}
