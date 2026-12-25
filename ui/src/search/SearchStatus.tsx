import type { SearchApi } from "./useSearch";

const n = (value: number) => value.toLocaleString("vi-VN");
const clock = (ms: number) => new Date(ms).toLocaleTimeString("vi-VN", { hour: "2-digit", minute: "2-digit" });

/** Đọc tới đâu, được bao nhiêu kết quả, và kết quả có thể thiếu hay cũ không. */
export function SearchStatus({ found, blank, onShowHidden }: { found: SearchApi; blank: boolean; onShowHidden(): void }) {
  const s = found.status;
  if (!s) return <div className="search-status">Đang đọc…</div>;
  const results = `${n(s.total)} kết quả${s.hidden ? ` và ${n(s.hidden)} mục ẩn` : ""}`;
  const read = `${n(s.read)} mục`;
  const text = {
    reading: `Đang đọc… ${read}${blank ? "" : `, ${results}`}`,
    done: blank ? `Đã đọc ${read}` : `${results} trong ${read}`,
    stopped: `Đã dừng, kết quả có thể thiếu.${blank ? "" : ` ${results}`}`,
  }[s.phase];
  const old = s.stale
    ? "Có thể đã cũ, F5 để đọc lại"
    : found.opened?.gap && s.finishedMs !== null
      ? `Đọc lúc ${clock(s.finishedMs)}, F5 để đọc lại`
      : "";
  return (
    <div className="search-status">
      <span>
        {text}
        {s.unreadable > 0 && `, ${n(s.unreadable)} thư mục không đọc được`}
        {old && `. ${old}`}
      </span>
      {s.phase === "reading" && (
        <button type="button" className="secondary" onClick={found.stop}>
          Dừng
        </button>
      )}
      {s.hidden > 0 && !blank && (
        <button type="button" className="secondary" onClick={onShowHidden}>
          Hiện
        </button>
      )}
    </div>
  );
}
