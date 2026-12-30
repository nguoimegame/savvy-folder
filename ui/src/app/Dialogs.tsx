import { t, tm } from "../i18n";
import { Palette } from "../menu/Palette";
import { AppsDialog } from "../ops/AppsDialog";
import { CleanupDialog } from "../ops/CleanupDialog";
import { CompareDialog } from "../ops/CompareDialog";
import { ConfirmDialog, PromptDialog } from "../ops/ConfirmDialog";
import { DuplicatesDialog } from "../ops/DuplicatesDialog";
import { FreeSpaceDialog } from "../ops/FreeSpaceDialog";
import { HabitsDialog } from "../ops/HabitsDialog";
import { ImagesDialog } from "../ops/ImagesDialog";
import { NamesDialog } from "../ops/NamesDialog";
import { PerformanceDialog } from "../ops/PerformanceDialog";
import { PoorPhotosDialog } from "../ops/PoorPhotosDialog";
import { RenameDialog } from "../ops/RenameDialog";
import { RoundupDialog } from "../ops/RoundupDialog";
import { SimilarDialog } from "../ops/SimilarDialog";
import { VersionsDialog } from "../ops/VersionsDialog";
import { formatCount, formatSize } from "../listing/format";
import { paletteCommands } from "./commands";
import type { Freed } from "../ipc";
import type { AppApi } from "./useApp";

const freedText = ({ bytes, left, binError }: Freed) =>
  [t("Đã giải phóng {0}.", formatSize(bytes)), left && t("{0} file đang được dùng nên còn lại.", formatCount(left)), binError && tm(binError)].filter(Boolean).join(" ");

/** All active dialogs. Confirming or dismissing closes the dialog first before running the
    action. */
export function Dialogs({ app }: { app: AppApi }) {
  const { ipc, dialogs, actions: { ops, report, pinned }, explorer: { setProblem, failed } } = app;
  const { destroy, renameTile, password, cleanup, names, rules, habits, roundup, renameMany, images, duplicates, similar, poorPhotos, versions, freeSpace, apps, performance, compare, palette } = dialogs.shown;
  return (
    <>
      {destroy && (
        <ConfirmDialog
          title={t("Xóa vĩnh viễn")}
          text={t("Xóa vĩnh viễn {0}? Việc này không qua Thùng rác và không hoàn tác được.", destroy.what)}
          action={t("Xóa vĩnh viễn")}
          onConfirm={() => {
            dialogs.close("destroy");
            ops.destroy(destroy.session, destroy.ids);
          }}
          onClose={() => dialogs.close("destroy")}
        />
      )}
      {renameTile && (
        <PromptDialog
          title={t("Đổi tên")}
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
          title={t("File nén có mật khẩu")}
          label={t("Mật khẩu")}
          action={t("Mở")}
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
      {rules && (
        <CleanupDialog
          rules
          ipc={ipc}
          session={rules.session}
          onClose={() => dialogs.close("rules")}
          onApply={(names) => {
            dialogs.close("rules");
            ops.applyRules(rules.session, names);
          }}
        />
      )}
      {habits && <HabitsDialog ipc={ipc} session={habits.session} onChange={app.rules.changed} onClose={() => dialogs.close("habits")} />}
      {roundup && (
        <RoundupDialog
          ipc={ipc}
          session={roundup.session}
          onClose={() => dialogs.close("roundup")}
          onApply={(names) => {
            dialogs.close("roundup");
            ops.roundup(roundup.session, names);
          }}
        />
      )}
      {names && (
        <NamesDialog
          ipc={ipc}
          session={names.session}
          ids={names.ids}
          onClose={() => dialogs.close("names")}
          onApply={(ids, to) => {
            dialogs.close("names");
            ops.renameList(names.session, ids, to);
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
            setProblem(t("Đang đổi ảnh…"));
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
      {similar && (
        <SimilarDialog
          ipc={ipc}
          path={similar.path}
          onClose={() => dialogs.close("similar")}
          onApply={(chosen) => {
            dialogs.close("similar");
            report(ipc.deleteDuplicates(chosen).then((summary) => summary.message));
          }}
        />
      )}
      {poorPhotos && (
        <PoorPhotosDialog
          ipc={ipc}
          path={poorPhotos.path}
          onClose={() => dialogs.close("poorPhotos")}
          onApply={(chosen) => {
            dialogs.close("poorPhotos");
            report(ipc.deletePoorPhotos(chosen).then((summary) => summary.message));
          }}
        />
      )}
      {apps && <AppsDialog ipc={ipc} onClose={() => dialogs.close("apps")} />}
      {performance && <PerformanceDialog ipc={ipc} onClose={() => dialogs.close("performance")} />}
      {versions && (
        <VersionsDialog
          ipc={ipc}
          path={versions.path}
          onClose={() => dialogs.close("versions")}
          onApply={(chosen) => {
            dialogs.close("versions");
            report(ipc.deleteDuplicates(chosen).then((summary) => summary.message));
          }}
        />
      )}
      {freeSpace && (
        <FreeSpaceDialog
          ipc={ipc}
          path={freeSpace.path}
          onClose={() => dialogs.close("freeSpace")}
          onSystem={() => {
            dialogs.close("freeSpace");
            void ipc.freeSpaceSystem(freeSpace.path).catch(failed);
          }}
          onApply={(kinds, bin) => {
            dialogs.close("freeSpace");
            // Refresh the sidebar to show the updated free space.
            report(ipc.freeSpaceClean(freeSpace.path, kinds, bin).then(freedText).finally(pinned));
            setProblem(t("Đang giải phóng dung lượng…"));
          }}
        />
      )}
      {compare && (
        <CompareDialog
          ipc={ipc}
          left={compare.left}
          right={compare.right}
          theme={app.theme}
          onClose={() => dialogs.close("compare")}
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
