import { Palette } from "../menu/Palette";
import { CleanupDialog } from "../ops/CleanupDialog";
import { CompareDialog } from "../ops/CompareDialog";
import { ConfirmDialog, PromptDialog } from "../ops/ConfirmDialog";
import { DuplicatesDialog } from "../ops/DuplicatesDialog";
import { ImagesDialog } from "../ops/ImagesDialog";
import { RenameDialog } from "../ops/RenameDialog";
import { paletteCommands } from "./commands";
import type { AppApi } from "./useApp";

/** Mọi hộp thoại đang hỏi. Trả lời hay bỏ thì đóng trước, rồi mới làm việc. */
export function Dialogs({ app }: { app: AppApi }) {
  const { ipc, dialogs, actions: { ops, report }, explorer: { setProblem, failed } } = app;
  const { destroy, renameTile, password, cleanup, renameMany, images, duplicates, compare, palette } = dialogs.shown;
  return (
    <>
      {destroy && (
        <ConfirmDialog
          title="Xóa vĩnh viễn"
          text={`Xóa vĩnh viễn ${destroy.what}? Việc này không qua Thùng rác và không hoàn tác được.`}
          action="Xóa vĩnh viễn"
          onConfirm={() => {
            dialogs.close("destroy");
            ops.destroy(destroy.session, destroy.ids);
          }}
          onClose={() => dialogs.close("destroy")}
        />
      )}
      {renameTile && (
        <PromptDialog
          title="Đổi tên"
          value={renameTile.name}
          onDone={(name) => {
            dialogs.close("renameTile");
            ops.rename(0, name);
          }}
          onClose={() => dialogs.close("renameTile")}
        />
      )}
      {password && (
        <PromptDialog
          title="File nén có mật khẩu"
          label="Mật khẩu"
          action="Mở"
          secret
          value=""
          onDone={(typed) => {
            dialogs.close("password");
            void ipc.zipPassword(typed).then(password.retry, failed);
          }}
          onClose={() => dialogs.close("password")}
        />
      )}
      {cleanup && (
        <CleanupDialog
          ipc={ipc}
          session={cleanup.session}
          onClose={() => dialogs.close("cleanup")}
          onApply={(names) => {
            dialogs.close("cleanup");
            ops.cleanup(cleanup.session, names);
          }}
        />
      )}
      {images && (
        <ImagesDialog
          count={images.ids.length}
          onClose={() => dialogs.close("images")}
          onApply={(format, maxSide) => {
            dialogs.close("images");
            report(ipc.convertImages(images.session, images.ids, format, maxSide));
            setProblem("Đang đổi ảnh…");
          }}
        />
      )}
      {duplicates && (
        <DuplicatesDialog
          ipc={ipc}
          path={duplicates.path}
          onClose={() => dialogs.close("duplicates")}
          onApply={(chosen) => {
            dialogs.close("duplicates");
            report(ipc.deleteDuplicates(chosen).then((summary) => summary.message));
          }}
        />
      )}
      {compare && (
        <CompareDialog
          ipc={ipc}
          left={compare.left}
          right={compare.right}
          onClose={() => dialogs.close("compare")}
          onSync={(from, to, rels) => {
            dialogs.close("compare");
            report(ipc.syncFolders(from, to, rels).then((summary) => summary.message));
          }}
        />
      )}
      {renameMany && (
        <RenameDialog
          items={renameMany.items}
          onDone={(names) => {
            dialogs.close("renameMany");
            ops.renameList(renameMany.session, renameMany.items.map((i) => i.id), names);
          }}
          onClose={() => dialogs.close("renameMany")}
        />
      )}
      {palette && <Palette commands={paletteCommands(app)} onClose={() => dialogs.close("palette")} />}
    </>
  );
}
