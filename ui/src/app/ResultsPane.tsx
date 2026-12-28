import { Art } from "../decor/Art";
import { t } from "../i18n";
import { type Deep, DeepSearch } from "../search/DeepSearch";
import { SearchHints } from "../search/SearchHints";
import { SearchStatus } from "../search/SearchStatus";
import { Understood } from "../search/Understood";
import { ListTable } from "./ListTable";
import type { AppApi } from "./useApp";

/** Khung kết quả tìm kiếm. */
export function ResultsPane({ app }: { app: AppApi }) {
  const { ipc, results, explorer } = app;
  const { query, path, found, history, setView, go, revealIn, setProblem } = explorer;
  const { deep, blank } = results;
  if (deep)
    return (
      <div className="results">
        <DeepSearch ipc={ipc} deep={deep} onGo={go} onReveal={revealIn} onClose={results.closeDeep} onError={setProblem} />
      </div>
    );
  const others: [string, Deep][] = [
    [t("Tìm trong nội dung file"), { query, path }],
    [t("Tìm trên cả máy"), { query, path: null }],
    [t("Tìm chữ trong ảnh"), { query, path, kind: "images" }],
    [t("Tìm theo nghĩa"), { query, path, kind: "meaning" }],
  ];
  return (
    <div className="results">
      {!blank && (
        <>
          <div className="deep-bar">
            {others.map(([label, next]) => (
              <button key={label} type="button" className="secondary" onClick={() => results.searchDeep(next)}>
                {label}
              </button>
            ))}
            <button type="button" className="secondary" aria-pressed={results.saved} onClick={results.toggleSaved}>
              {t(results.saved ? "Bỏ lưu câu tìm" : "Lưu câu tìm")}
            </button>
          </div>
          <Understood key={query} query={query} onApply={(next) => history.update({ query: next })} />
        </>
      )}
      <SearchStatus found={found} blank={blank} onShowHidden={() => setView((v) => ({ ...v, showHidden: true }))} />
      {blank ? (
        <SearchHints searches={results.searches} onPick={(picked) => history.update({ query: picked })} />
      ) : found.total ? (
        <ListTable app={app} />
      ) : (
        <div className="state">
          {found.done && <Art name="nomatch" />}
          <p>{found.done ? t("Không có mục nào khớp “{0}”", query) : t("Đang đọc, chưa thấy mục nào khớp")}</p>
        </div>
      )}
    </div>
  );
}
