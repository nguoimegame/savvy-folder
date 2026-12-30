import { t, tm } from "../i18n";
import { formatCount, formatSize } from "../listing/format";
import { QueueStatus } from "../ops/QueueStatus";
import { ZipProgress } from "../ops/ZipProgress";
import type { AppApi } from "./useApp";

export function StatusBar({ app: { ipc, git, dual, selection, explorer, actions } }: { app: AppApi }) {
  const { searching, onMap, atHome, listing, selected, problem } = explorer;
  const { ops, queued } = actions;
  const { size } = selection;
  const status = problem || (dual.shown && dual.status) || ops.status?.message;
  return (
    <footer>
      {/* Result count is already in the search status bar; Space map also has its own status bar. */}
      {searching
        ? t("Tìm kiếm")
        : !onMap &&
          !atHome &&
          (listing.done || listing.error
            ? t("{0} mục", formatCount(listing.total))
            : t("{0} mục, đang đọc...", formatCount(listing.total)))}
      {!onMap && selected.size > 0 && (
        <span>
          {" "}
          {size != null
            ? t("· đã chọn {0} · {1}", formatCount(selected.size), formatSize(size))
            : t("· đã chọn {0}", formatCount(selected.size))}
        </span>
      )}
      <span role="status"> {status && tm(status)}</span>
      {git && <span className="mute"> · Git: {git.branch}</span>}
      {queued > 0 && <QueueStatus ipc={ipc} />}
      {ops.busy && <ZipProgress ipc={ipc} />}
      {ops.status?.undoable && (
        <button type="button" className="undo" onClick={ops.undo}>
          {t("Hoàn tác")}
        </button>
      )}
    </footer>
  );
}
