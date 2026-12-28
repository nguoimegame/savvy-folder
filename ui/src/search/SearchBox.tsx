import { useEffect, useRef } from "react";
import { t, tm } from "../i18n";
import { Icon } from "../Icon";

export interface SearchBoxProps {
  /** Tên thư mục đang tìm. */
  folder: string;
  query: string;
  error?: string;
  /** Khác 0 thì đưa con trỏ vào ô, mỗi lần đổi. */
  focusRequest: number;
  onQuery(query: string): void;
  /** Sang kết quả đầu tiên. */
  onDown(): void;
  onClose(): void;
}

export function SearchBox({ folder, query, error, focusRequest, onQuery, onDown, onClose }: SearchBoxProps) {
  const box = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (!focusRequest) return;
    box.current?.focus();
    box.current?.select();
  }, [focusRequest]);
  const label = t("Tìm trong {0}", folder);
  return (
    <div className="filter search">
      <Icon name="search" />
      <input
        ref={box}
        role="searchbox"
        aria-label={label}
        aria-invalid={!!error}
        aria-describedby={error ? "search-error" : undefined}
        placeholder={label}
        value={query}
        spellCheck={false}
        autoComplete="off"
        onChange={(e) => onQuery(e.target.value)}
        onKeyDown={(e) => {
          // Đang ghép chữ thì mũi tên là của bộ gõ. Esc do App xử lý, vì nó chạy cả khi con trỏ ở danh sách.
          if (e.key !== "ArrowDown" || e.nativeEvent.isComposing) return;
          e.preventDefault();
          onDown();
        }}
      />
      <button type="button" className="search-close" aria-label={t("Đóng tìm kiếm (Esc)")} title={t("Đóng tìm kiếm (Esc)")} onClick={onClose}>
        <Icon name="close" />
      </button>
      {error && (
        <p id="search-error" role="alert">
          {tm(error)}
        </p>
      )}
    </div>
  );
}
