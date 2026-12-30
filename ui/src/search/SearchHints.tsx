import { msg, t } from "../i18n";
import type { Searches } from "./saved";
const HINTS = [
  ["ke hoach", msg("Tên có cả hai chữ, không cần gõ dấu")],
  ["ext:docx;pdf", msg("Theo đuôi file")],
  ["size:>10mb", msg("Lớn hơn 10 MB")],
  ["dm:7days", msg("Sửa trong 7 ngày gần đây")],
  ['"bao cao" !nhap', msg("Có đúng cụm này, không có chữ “nhap”")],
  ["*.jpg | *.png", msg("Khớp một trong hai mẫu")],
  ["author:an datetaken:2025", msg("Tác giả, ngày chụp, tags:… (bấm “Tìm trong nội dung file”)")],
];

/** Syntax examples shown while the search box is empty. */
export function SearchHints({ searches, onPick }: { searches: Searches; onPick(query: string): void }) {
  const group = (title: string, queries: string[]) =>
    queries.length > 0 && (
      <div className="past">
        <span>{title}</span>
        {queries.map((q) => (
          <button key={q} type="button" className="secondary" onClick={() => onPick(q)}>
            {q}
          </button>
        ))}
      </div>
    );
  return (
    <div className="state">
      {group(t("Đã lưu"), searches.saved)}
      {group(t("Gần đây"), searches.recent)}
      <p>{t("Gõ để tìm trong thư mục này và mọi thư mục con")}</p>
      <dl className="hints">
        {HINTS.map(([example, meaning]) => (
          <div key={example}>
            <dt>{example}</dt>
            <dd>{t(meaning)}</dd>
          </div>
        ))}
      </dl>
    </div>
  );
}
