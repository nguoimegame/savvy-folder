import { t } from "../i18n";
import { formatCount as n } from "../listing/format";
import type { SearchApi } from "./useSearch";

const clock = (ms: number) => new Date(ms).toLocaleTimeString("vi-VN", { hour: "2-digit", minute: "2-digit" });

/** Đọc tới đâu, được bao nhiêu kết quả, và kết quả có thể thiếu hay cũ không. */
export function SearchStatus({ found, blank, onShowHidden }: { found: SearchApi; blank: boolean; onShowHidden(): void }) {
  const s = found.status;
  if (!s) return <div className="search-status">{t("Đang đọc…")}</div>;
  const results = s.hidden ? t("{0} kết quả và {1} mục ẩn", n(s.total), n(s.hidden)) : t("{0} kết quả", n(s.total));
  const read = t("{0} mục", n(s.read));
  const text = {
    reading: blank ? t("Đang đọc… {0}", read) : t("Đang đọc… {0}, {1}", read, results),
    done: blank ? t("Đã đọc {0}", read) : t("{0} trong {1}", results, read),
    stopped: blank ? t("Đã dừng, kết quả có thể thiếu.") : t("Đã dừng, kết quả có thể thiếu. {0}", results),
  }[s.phase];
  const old = s.stale
    ? t("Có thể đã cũ, F5 để đọc lại")
    : found.opened?.gap && s.finishedMs !== null
      ? t("Đọc lúc {0}, F5 để đọc lại", clock(s.finishedMs))
      : "";
  return (
    <div className="search-status">
      <span>
        {text}
        {s.unreadable > 0 && t(", {0} thư mục không đọc được", n(s.unreadable))}
        {old && `. ${old}`}
      </span>
      {s.phase === "reading" && (
        <button type="button" className="secondary" onClick={found.stop}>
          {t("Dừng")}
        </button>
      )}
      {s.hidden > 0 && !blank && (
        <button type="button" className="secondary" onClick={onShowHidden}>
          {t("Hiện")}
        </button>
      )}
    </div>
  );
}
