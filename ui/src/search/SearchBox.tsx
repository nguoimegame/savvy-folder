import { useEffect, useRef } from "react";
import { t, tm } from "../i18n";
import { Icon } from "../Icon";

export interface SearchBoxProps {
  /** Name of the folder being searched. */
  folder: string;
  query: string;
  error?: string;
  /** When non-zero, focuses the input on each change. */
  focusRequest: number;
  onQuery(query: string): void;
  /** Jump to the first result. */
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
          // While composing text, arrow keys belong to the IME. App handles Esc so it works even when focus
          // is in the list.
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
