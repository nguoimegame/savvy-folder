import { FileTable } from "../listing/FileTable";
import { sortBy } from "./commands";
import type { AppApi } from "./useApp";

/** Bảng file của khung chính: thư mục đang mở, hoặc kết quả tìm. */
export function ListTable({ app }: { app: AppApi }) {
  const { ipc, prefs, changePrefs, dual, labels, git, selection, actions, explorer } = app;
  const { searching, rows, scroller, selected, setSelected, view, reveal, editing, layout, tabFor, setBlankMenu, openContaining } = explorer;
  return (
    <FileTable
      inactive={!!dual.shown?.active}
      onPeek={() => selection.setPeeking(true)}
      folderSizes={prefs.folderSizes}
      labelOf={labels.of}
      gitOf={(row) => git?.entries[row.name.toLowerCase()]}
      listing={rows}
      scroller={scroller}
      selected={selected}
      onSelect={setSelected}
      onOpen={actions.open}
      onOpenMany={actions.openSelected}
      onMiddle={(row) => actions.withFolder(row, tabFor)}
      onContextMenu={actions.contextMenu}
      onDragOut={actions.dragOut}
      sort={view}
      onSort={(key) => sortBy(app, key)}
      reveal={reveal}
      editing={editing}
      cut={selection.cut}
      onEdit={actions.finishRename}
      onBlankMenu={searching ? undefined : setBlankMenu}
      showFolder={searching}
      hideExt={prefs.hideExt}
      layout={layout}
      ipc={ipc}
      columnSet={prefs.columns}
      onColumns={(columns) => changePrefs({ columns })}
      group={searching ? undefined : view.group}
      checkboxes={prefs.checkboxes}
      onReveal={searching ? openContaining : undefined}
    />
  );
}
