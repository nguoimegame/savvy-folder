const HINTS = [
  ["ke hoach", "Tên có cả hai chữ, không cần gõ dấu"],
  ["ext:docx;pdf", "Theo đuôi file"],
  ["size:>10mb", "Lớn hơn 10 MB"],
  ["dm:7days", "Sửa trong 7 ngày gần đây"],
  ['"bao cao" !nhap', "Có đúng cụm này, không có chữ “nhap”"],
  ["*.jpg | *.png", "Khớp một trong hai mẫu"],
];

/** Vài ví dụ cú pháp, hiện khi ô tìm còn trống. */
export function SearchHints() {
  return (
    <div className="state">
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
