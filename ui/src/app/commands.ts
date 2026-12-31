/** Commands shown in menus, the command bar, and the command palette. Declares which commands
    exist, when they are enabled, and which `app` action they call; actual work lives in hooks. */
import { msg, t } from "../i18n";
import type { SortKey } from "../ipc";
import { hasColumns, type Layout, LAYOUTS } from "../listing/layouts";
import type { Command, Entry } from "../menu/Menu";
import { ACTIONS } from "../nav/hotkeys";
import { BIN, GALLERY, HOME, NET, parentOf, WEBSITES } from "../nav/path";
import { LABELS } from "../ops/labels";
import { READABLE } from "./useActions";
import type { AppApi } from "./useApp";

/** View names, so the command palette labels them clearly as views. */
const LAYOUT_NAMES = new Set<string>(Object.values(LAYOUTS).map((l) => l.label));

/** Extractable archive extensions: ZIP is handled by the app, the rest use Windows `tar.exe`. */
const ARCHIVES = ["zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "xz", "zst"];
const isArchive = (ext: string) => ARCHIVES.includes(ext.toLowerCase());

const SORTS: [SortKey, string][] = [
  ["name", msg("Sắp theo Tên")],
  ["modified", msg("Sắp theo Ngày sửa")],
  ["created", msg("Sắp theo Ngày tạo")],
  ["type", msg("Sắp theo Loại")],
  ["size", msg("Sắp theo Dung lượng")],
];
const GROUPS: [SortKey | undefined, string][] = [
  [undefined, msg("Không nhóm")],
  ["name", msg("Nhóm theo Tên")],
  ["modified", msg("Nhóm theo Ngày sửa")],
  ["type", msg("Nhóm theo Loại")],
  ["size", msg("Nhóm theo Dung lượng")],
];

/** Clicking the active sort column reverses direction; a new column puts largest/newest first,
    except Name. */
export const sortBy = ({ explorer: { choose, view } }: AppApi, key: SortKey) => choose({ key, desc: view.key === key ? !view.desc : key !== "name" });

/** Compress and extract. */
function archiveEntries({ explorer: { searching, onMap, selected }, actions: { ops, inZip }, selection: { one } }: AppApi): Command[] {
  if (searching || onMap) return [];
  if (inZip) return [{ label: t("Giải nén"), run: () => ops.extract([...selected]) }];
  return [
    ...(selected.size ? [{ label: t("Nén"), run: () => ops.compress([...selected]) }] : []),
    ...(one?.kind === "file" && isArchive(one.ext) ? [{ label: t("Giải nén"), run: () => ops.extract([one.id]) }] : []),
  ];
}

function shareEntries({ ipc, explorer: { searching, onMap, rows, selected, failed }, actions: { inZip }, selection: { one } }: AppApi): Command[] {
  const { session } = rows;
  if (searching || onMap || inZip || session === undefined || !selected.size) return [];
  return [
    { label: t("Chia sẻ"), run: () => void ipc.shareItems(session, [...selected]).catch(failed) },
    ...(one?.kind === "file" ? [{ label: t("Mở bằng"), run: () => void ipc.openWith(session, one.id).catch(failed) }] : []),
  ];
}

const sendEntries = ({ ipc, explorer: { rows, selected, failed }, actions: { sendTargets } }: AppApi): Entry[] =>
  sendTargets.map((target) => ({
    label: target.replace(/\.[^.]+$/, ""),
    icon: "send",
    run: () => {
      if (rows.session !== undefined) void ipc.sendTo(rows.session, [...selected], target).catch(failed);
    },
  }));

const pickEntries = ({ explorer: { selected, setSelected }, selection: { selectAll } }: AppApi): Entry[] => [
  { label: t("Chọn tất cả"), icon: "selectAll", keys: "Ctrl A", run: () => selectAll(false) },
  { label: t("Bỏ chọn"), icon: "deselect", keys: "Esc", disabled: !selected.size, run: () => setSelected(new Set()) },
  { label: t("Đảo lựa chọn"), icon: "invert", run: () => selectAll(true) },
];

function viewEntries(app: AppApi): Entry[] {
  const { prefs, changePrefs, dialogs, dual, results, actions: { ops }, explorer: { rows, path, atHome, layout, view, choose } } = app;
  const compare = () => {
    const right = dual.pane.current?.path;
    if (right) dialogs.ask("compare", { left: path, right });
  };
  return [
    ...(Object.keys(LAYOUTS) as Layout[]).map((name) => ({
      label: LAYOUTS[name].label,
      checked: name === layout,
      keys: `Ctrl Shift ${LAYOUTS[name].digit}`,
      run: () => choose({ layout: name }),
    })),
    // Views without a header row sort from here.
    ...(hasColumns(layout)
      ? []
      : ([
          "-",
          ...SORTS.map(([key, label]) => ({ label: t(label), checked: view.key === key, run: () => sortBy(app, key) })),
        ] as Entry[])),
    "-",
    ...GROUPS.map(([group, label]) => ({ label: t(label), checked: view.group === group, run: () => choose({ group }) })),
    "-",
    { label: t("Dung lượng thư mục"), checked: !!prefs.folderSizes, run: () => changePrefs({ folderSizes: !prefs.folderSizes }) },
    { label: t("Dọn thư mục này…"), icon: "clean", disabled: !ops.can.create, run: () => dialogs.ask("cleanup", { session: rows.session! }) },
    { label: t("Tổng kết thư mục này…"), icon: "chart", disabled: !ops.can.create, run: () => dialogs.ask("roundup", { session: rows.session! }) },
    { label: t("Tìm file trùng…"), icon: "duplicate", disabled: atHome, run: () => dialogs.ask("duplicates", { path }) },
    { label: t("Tìm ảnh gần giống…"), icon: "images", disabled: atHome, run: () => dialogs.ask("similar", { path }) },
    { label: t("Tìm ảnh mờ, thiếu sáng…"), icon: "dim", disabled: atHome, run: () => dialogs.ask("poorPhotos", { path }) },
    { label: t("Tìm phiên bản tài liệu…"), icon: "clock", disabled: atHome, run: () => dialogs.ask("versions", { path }) },
    { label: t("Xem phẳng cả thư mục con"), icon: "layers", disabled: atHome, run: results.flatten },
    { label: t("Mục có nhãn trong thư mục này"), icon: "label", disabled: atHome, run: results.showLabelled },
    { label: t("So sánh hai khung…"), icon: "compare", disabled: !dual.shown, run: compare },
    { label: t("Trạng thái Git"), checked: !!prefs.git, run: () => changePrefs({ git: !prefs.git }) },
    { label: t("Cột lồng nhau"), checked: !!prefs.miller, run: () => changePrefs({ miller: !prefs.miller }) },
  ];
}

/** Command bar buttons after the built-in ones. */
export function barEntries(app: AppApi): Command[] {
  const { prefs, changePrefs, dual, dialogs, rules, inDownloads, explorer: { searching, onMap, selected, rows }, actions } = app;
  return [
    ...(rules.hits && !searching && !onMap ? [{ label: t("{0} file khớp luật", rules.hits), run: () => dialogs.ask("rules", { session: rows.session! }) }] : []),
    ...(inDownloads && !searching && !onMap && rows.session !== undefined ? [{ label: t("Tổng kết"), run: () => dialogs.ask("roundup", { session: rows.session! }) }] : []),
    ...(rules.habits && !searching && !onMap ? [{ label: t("Gợi ý luật"), run: () => dialogs.ask("habits", { session: rows.session! }) }] : []),
    ...archiveEntries(app),
    ...shareEntries(app),
    ...(actions.canRenameMany ? [{ label: t("Đổi tên nhiều…"), run: actions.askRenameMany }] : []),
    ...(actions.canTerminal && !searching ? [{ label: "Terminal", run: actions.terminal }] : []),
    ...(dual.shown && selected.size
      ? [
          { label: t("Chép ▶"), run: () => dual.send(false) },
          { label: t("Chuyển ▶"), run: () => dual.send(true) },
        ]
      : []),
    ...(!onMap && !searching ? [{ label: t(dual.open ? "Một khung" : "Hai khung"), run: dual.toggle }] : []),
    { label: t(prefs.details ? "Ẩn chi tiết" : "Hiện chi tiết"), run: () => changePrefs({ details: !prefs.details }) },
  ];
}

/** Command bar menus. */
export function barMenus(app: AppApi): { label: string; entries: Entry[] }[] {
  if (app.explorer.onMap) return [];
  const sends = shareEntries(app).length ? sendEntries(app) : [];
  return [
    ...(sends.length ? [{ label: t("Gửi đến"), entries: sends }] : []),
    { label: t("Chọn"), entries: pickEntries(app) },
    { label: t("Kiểu xem"), entries: viewEntries(app) },
  ];
}

/** App commands in the context menu for items `ids`. */
export function itemEntries(app: AppApi, session: number, ids: number[], targets?: string[]): Entry[] {
  const { ipc, explorer: { rows, searching, tabFor, newWindow, setEditing, failed }, actions: { ops, inZip, open, withFolder, pinned, askNames, compareLeft, markCompare, compare } } = app;
  const one = ids.length === 1 ? rows.find(ids[0]) : undefined;
  return [
    ...(one ? [{ id: "open", label: t("Mở"), icon: "open", keys: "Enter", run: () => open(one) } as const] : []),
    ...(one?.kind === "folder"
      ? ([
          { id: "newTab", label: t("Mở trong tab mới"), icon: "tab", run: () => withFolder(one, tabFor) },
          { id: "newWindow", label: t("Mở trong cửa sổ mới"), icon: "window", run: () => withFolder(one, newWindow) },
          { id: "pin", label: t("Ghim vào cột trái"), icon: "pin", run: () => withFolder(one, (full) => void ipc.pin(full).then(pinned, failed)) },
        ] as Entry[])
      : []),
    ...(one?.kind === "file"
      ? ([{ id: "favorite", label: t("Thêm vào Yêu thích"), icon: "star", run: () => void ipc.rowPath(session, one.id).then(ipc.favorite).catch(failed) }] as Entry[])
      : []),
    ...(one ? (["-"] as Entry[]) : []),
    { id: "cut", label: t("Cắt"), icon: "cut", keys: "Ctrl X", run: () => ops.copy(true, ids) },
    { id: "copy", label: t("Sao chép"), icon: "copy", keys: "Ctrl C", run: () => ops.copy(false, ids) },
    ...(one?.kind === "folder" && !searching ? [{ id: "pasteInto", label: t("Dán vào thư mục này"), icon: "paste", run: () => ops.paste(one.id) } as const] : []),
    // Always include this item upfront: adding it after loading shifts items below under the cursor.
    ...(!searching && !inZip
      ? [
          {
            id: "moveTo",
            label: t("Chuyển đến"),
            icon: "moveTo",
            items: !targets ? t("Đang tải…") : targets.length ? targets.map((dest) => ({ label: dest, icon: "folder" as const, run: () => ops.moveTo(session, ids, dest) })) : t("Chưa có nơi nào để gợi ý"),
          } as const,
        ]
      : []),
    ...(!inZip && ids.length === 2 ? [{ id: "compare", label: t("So sánh hai mục đang chọn"), icon: "compare", run: () => compare(session, ids) } as const] : []),
    ...(!inZip && one && compareLeft ? [{ id: "compare", label: t("So sánh với {0}", compareLeft.name), icon: "compare", run: () => compare(session, ids) } as const] : []),
    ...(!inZip && one ? [{ id: "compare", label: t("Chọn để so sánh"), icon: "selectAll", run: () => markCompare(session, one) } as const] : []),
    "-",
    ...(one ? [{ id: "rename", label: t("Đổi tên"), icon: "rename", keys: "F2", run: () => setEditing(one.id) } as const] : []),
    ...(!searching && !inZip && ids.some((id) => READABLE.includes(rows.find(id)?.ext.toLowerCase() ?? "")) ? [{ id: "suggestName", label: t("Gợi ý tên theo nội dung…"), icon: "sparkle", run: () => askNames(ids) } as const] : []),
    ...(searching
      ? []
      : ([
          { id: "compress", label: t("Nén thành ZIP"), icon: "archive", run: () => ops.compress(ids) },
          ...((one && isArchive(one.ext)) || inZip
            ? [{ id: "extract", label: t(inZip ? "Giải nén mục đã chọn" : "Giải nén tất cả"), icon: "extract", run: () => ops.extract(ids) }]
            : []),
        ] as Entry[])),
    { id: "delete", label: t("Xóa"), icon: "trash", keys: "Delete", run: () => ops.remove(ids) },
  ];
}

/** All commands for the command palette. */
export function paletteCommands(app: AppApi): Command[] {
  const { ipc, prefs, changePrefs, setSettingsOpen, dual, labels, shelf, explorer, actions } = app;
  const {
    path, atHome, onMap, searching, selected, view, history, canReopen,
    newTab, closeActiveTab, reopenTab, newWindow, up, back, forward, reload, request, go, search, show, toggleHidden, failed,
  } = explorer;
  const { ops, userCommands, canRenameMany, canTerminal, startRename, askRenameMany, askConvert, askNames, copyPaths, queuePaste, runUserCommand, terminal } = actions;
  // Pages not on a drive (Home, Network) default to drive C.
  const drive = `${/^[a-z]:/i.exec(path)?.[0] ?? "C:"}\\`.toUpperCase();
  const files: Command[] = atHome
    ? []
    : [
        { label: t("Thư mục mới"), keys: "Ctrl Shift N", disabled: !ops.can.create, run: () => ops.create(true) },
        { label: t("Tệp văn bản mới"), disabled: !ops.can.create, run: () => ops.create(false) },
        { label: t("Cắt"), keys: "Ctrl X", disabled: !ops.can.edit, run: () => ops.copy(true) },
        { label: t("Sao chép"), keys: "Ctrl C", disabled: !ops.can.edit, run: () => ops.copy(false) },
        { label: t("Dán"), keys: "Ctrl V", disabled: !ops.can.paste, run: () => ops.paste() },
        { label: t("Đổi tên"), keys: "F2", disabled: !ops.can.rename, run: startRename },
        { label: t("Đổi tên nhiều mục"), disabled: !canRenameMany, run: askRenameMany },
        { label: t("Xóa"), keys: "Delete", disabled: !ops.can.edit, run: () => ops.remove() },
        { label: t("Hoàn tác"), keys: "Ctrl Z", run: ops.undo },
        { label: t("Làm lại"), keys: "Ctrl Y", run: ops.redo },
        { label: t("Chép đường dẫn"), keys: "Ctrl Shift C", disabled: onMap || !selected.size, run: copyPaths },
        { label: t("So sánh hai mục đang chọn"), disabled: onMap || actions.inZip || selected.size !== 2, run: () => actions.compare(explorer.rows.session!, [...selected]) },
        { label: t("Thêm vào giá tạm"), disabled: onMap || !selected.size, run: shelf.add },
        ...LABELS.map(([color, name]) => ({ label: t("Nhãn: {0}", t(name)), disabled: onMap || !selected.size, run: () => labels.set(color) })),
        { label: t("Bỏ nhãn"), disabled: onMap || !selected.size, run: () => labels.set(null) },
        { label: t("Dán vào hàng đợi"), keys: "Ctrl Shift V", disabled: searching, run: queuePaste },
        { label: t("Gợi ý tên theo nội dung…"), disabled: onMap || searching || !selected.size, run: () => askNames() },
        { label: t("Đổi định dạng và cỡ ảnh…"), disabled: onMap || !selected.size, run: askConvert },
        ...userCommands.map((c) => ({ label: t("Chạy: {0}", c.name), run: () => runUserCommand(c.name) })),
        { label: t(dual.open ? "Đóng khung thứ hai" : "Hai khung cạnh nhau"), keys: "Ctrl Shift D", run: dual.toggle },
        { label: t("Mở Terminal tại đây"), disabled: !canTerminal, run: terminal },
        { label: t("Tìm trong thư mục con"), keys: "Ctrl K", run: search },
        { label: t("Lọc thư mục đang xem"), keys: "Ctrl F", run: () => request("filter") },
        ...archiveEntries(app),
        ...shareEntries(app),
        ...(pickEntries(app) as Command[]),
        ...(viewEntries(app).filter((v) => v !== "-") as Command[]).map((v) => ({ ...v, label: LAYOUT_NAMES.has(v.label) ? t("Kiểu xem: {0}", v.label) : v.label })),
        { label: t("Bản đồ dung lượng"), run: () => show("map") },
        { label: t("Danh sách"), run: () => show("list") },
        { label: t(view.showHidden ? "Ẩn file ẩn" : "Hiện file ẩn"), run: () => toggleHidden() },
        { label: t(prefs.details ? "Ẩn khung chi tiết" : "Hiện khung chi tiết"), keys: "Alt Shift P", run: () => changePrefs({ details: !prefs.details }) },
      ];
  const all: Command[] = [
    { label: t("Tab mới"), keys: "Ctrl T", run: () => newTab(path) },
    { label: t("Đóng tab"), keys: "Ctrl W", run: () => closeActiveTab() },
    { label: t("Mở lại tab vừa đóng"), keys: "Ctrl Shift T", disabled: !canReopen(), run: reopenTab },
    { label: t("Cửa sổ mới"), keys: "Ctrl N", run: () => newWindow(path) },
    { label: t("Lên thư mục cha"), keys: "Alt ↑", disabled: !parentOf(path), run: up },
    { label: t("Quay lại"), keys: "Alt ←", disabled: !history.canBack, run: back },
    { label: t("Tiến tới"), keys: "Alt →", disabled: !history.canForward, run: forward },
    { label: t("Đọc lại"), keys: "F5", run: reload },
    { label: t("Đi tới đường dẫn"), keys: "Ctrl L", run: () => request("address") },
    { label: t("Trang chủ"), run: () => go(HOME) },
    { label: t("Thùng rác"), run: () => go(BIN) },
    { label: t("Thư viện ảnh"), run: () => go(GALLERY) },
    { label: t("Mạng"), run: () => go(NET) },
    ...WEBSITES.map((w) => ({ label: w.label, run: () => go(w.path) })),
    { label: t("Giải phóng dung lượng ổ {0}…", drive.slice(0, 2)), run: () => app.dialogs.ask("freeSpace", { path: drive }) },
    { label: t("Gỡ ứng dụng…"), run: () => app.dialogs.ask("apps", true) },
    { label: t("Tối ưu hiệu năng…"), run: () => app.dialogs.ask("performance", true) },
    ...files,
    { label: t("Cài đặt"), run: () => setSettingsOpen(true) },
    { label: t("Toàn màn hình"), keys: "F11", run: () => void ipc.toggleFullscreen().catch(failed) },
  ];
  // If a shortcut was customized, the command palette displays the new key.
  return all.map((command) => {
    const action = ACTIONS.find(([, , standard]) => standard.replaceAll("+", " ") === command.keys);
    const mine = action && prefs.keys?.[action[0]];
    return mine ? { ...command, keys: mine.replaceAll("+", " ") } : command;
  });
}
