import { formatCount, formatSize } from "../listing/format";
import { QueueStatus } from "../ops/QueueStatus";
import { ZipProgress } from "../ops/ZipProgress";
import type { AppApi } from "./useApp";

export function StatusBar({ app: { ipc, git, dual, selection, explorer, actions } }: { app: AppApi }) {
  const { searching, onMap, atHome, listing, selected, problem } = explorer;
  const { ops, queued } = actions;
  const { size } = selection;
  return (
    <footer>
      {/* Số kết quả đã có ở dòng trạng thái của tìm kiếm, Bản đồ cũng có dòng trạng thái riêng. */}
      {searching ? "Tìm kiếm" : !onMap && !atHome && `${formatCount(listing.total)} mục${listing.done || listing.error ? "" : ", đang đọc..."}`}
      {!onMap && selected.size > 0 && (
        <span>
          {" "}
          · đã chọn {formatCount(selected.size)}
          {size != null && ` · ${formatSize(size)}`}
        </span>
      )}
      <span role="status"> {problem || (dual.shown && dual.status) || ops.status?.message}</span>
      {git && <span className="mute"> · Git: {git.branch}</span>}
      {queued > 0 && <QueueStatus ipc={ipc} />}
      {ops.busy && <ZipProgress ipc={ipc} />}
      {ops.status?.undoable && (
        <button type="button" className="undo" onClick={ops.undo}>
          Hoàn tác
        </button>
      )}
    </footer>
  );
}
