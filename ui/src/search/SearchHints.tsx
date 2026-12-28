import type { Searches } from "./saved";
const HINTS = [
  ["ke hoach", "Tên có cả hai chữ, không cần gõ dấu"],
  ["ext:docx;pdf", "Theo đuôi file"],
  ["size:>10mb", "Lớn hơn 10 MB"],
  ["dm:7days", "Sửa trong 7 ngày gần đây"],
  ['"bao cao" !nhap', "Có đúng cụm này, không có chữ “nhap”"],
  ["*.jpg | *.png", "Khớp một trong hai mẫu"],
  ["author:an datetaken:2025", "Tác giả, ngày chụp, tags:… (bấm “Tìm trong nội dung file”)"],
];

/** Vài ví dụ cú pháp, hiện khi ô tìm còn trống. */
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
      {group("Đã lưu", searches.saved)}
      {group("Gần đây", searches.recent)}
      <p>Gõ để tìm trong thư mục này và mọi thư mục con</p>
      <dl className="hints">
        {HINTS.map(([example, meaning]) => (
          <div key={example}>
            <dt>{example}</dt>
            <dd>{meaning}</dd>
          </div>
        ))}
      </dl>
    </div>
  );
}
