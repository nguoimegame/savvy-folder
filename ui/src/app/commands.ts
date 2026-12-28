/** Các lệnh hiện ra trong menu, thanh lệnh và bảng lệnh. Chỉ nói lệnh nào, lúc nào bấm được, và gọi
    việc nào của `app`; việc thật nằm ở các hook. */
import type { SortKey } from "../ipc";
import { hasColumns, type Layout, LAYOUTS } from "../listing/layouts";
import type { Command, Entry } from "../menu/Menu";
import { ACTIONS } from "../nav/hotkeys";
import { BIN, GALLERY, HOME, NET, parentOf } from "../nav/path";
import { LABELS } from "../ops/labels";
import type { AppApi } from "./useApp";

/** Tên các kiểu xem, để bảng lệnh ghi rõ chúng là kiểu xem. */
const LAYOUT_NAMES = new Set<string>(Object.values(LAYOUTS).map((l) => l.label));

/** Đuôi file nén giải được: ZIP do app đọc, còn lại nhờ `tar.exe` của Windows. */
const ARCHIVES = ["zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "xz", "zst"];
const isArchive = (ext: string) => ARCHIVES.includes(ext.toLowerCase());

const SORTS: [SortKey, string][] = [
  ["name", "Tên"],
  ["modified", "Ngày sửa"],
  ["created", "Ngày tạo"],
  ["type", "Loại"],
  ["size", "Dung lượng"],
];
const GROUPS: [SortKey | undefined, string][] = [
  [undefined, "Không nhóm"],
  ["name", "Nhóm theo Tên"],
  ["modified", "Nhóm theo Ngày sửa"],
  ["type", "Nhóm theo Loại"],
  ["size", "Nhóm theo Dung lượng"],
];

/** Bấm lại cột đang sắp thì đảo chiều; cột mới thì lớn, mới đứng trước, trừ tên. */
export const sortBy = ({ explorer: { choose, view } }: AppApi, key: SortKey) => choose({ key, desc: view.key === key ? !view.desc : key !== "name" });

/** Nén và giải nén. */
function archiveEntries({ explorer: { searching, onMap, selected }, actions: { ops, inZip }, selection: { one } }: AppApi): Command[] {
  if (searching || onMap) return [];
  if (inZip) return [{ label: "Giải nén", run: () => ops.extract([...selected]) }];
  return [
    ...(selected.size ? [{ label: "Nén", run: () => ops.compress([...selected]) }] : []),
    ...(one?.kind === "file" && isArchive(one.ext) ? [{ label: "Giải nén", run: () => ops.extract([one.id]) }] : []),
  ];
}

function shareEntries({ ipc, explorer: { searching, onMap, rows, selected, failed }, actions: { inZip }, selection: { one } }: AppApi): Command[] {
  const { session } = rows;
  if (searching || onMap || inZip || session === undefined || !selected.size) return [];
  return [
    { label: "Chia sẻ", run: () => void ipc.shareItems(session, [...selected]).catch(failed) },
    ...(one?.kind === "file" ? [{ label: "Mở bằng", run: () => void ipc.openWith(session, one.id).catch(failed) }] : []),
  ];
}

const sendEntries = ({ ipc, explorer: { rows, selected, failed }, actions: { sendTargets } }: AppApi): Entry[] =>
  sendTargets.map((target) => ({
    label: target.replace(/\.[^.]+$/, ""),
    run: () => {
      if (rows.session !== undefined) void ipc.sendTo(rows.session, [...selected], target).catch(failed);
    },
  }));

const pickEntries = ({ explorer: { selected, setSelected }, selection: { selectAll } }: AppApi): Entry[] => [
  { label: "Chọn tất cả", keys: "Ctrl A", run: () => selectAll(false) },
  { label: "Bỏ chọn", keys: "Esc", disabled: !selected.size, run: () => setSelected(new Set()) },
  { label: "Đảo lựa chọn", run: () => selectAll(true) },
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
    // Kiểu không có hàng tiêu đề thì sắp xếp từ đây.
    ...(hasColumns(layout)
      ? []
      : ([
          "-",
          ...SORTS.map(([key, label]) => ({ label: `Sắp theo ${label}`, checked: view.key === key, run: () => sortBy(app, key) })),
        ] as Entry[])),
    "-",
    ...GROUPS.map(([group, label]) => ({ label, checked: view.group === group, run: () => choose({ group }) })),
    "-",
    { label: "Dung lượng thư mục", checked: !!prefs.folderSizes, run: () => changePrefs({ folderSizes: !prefs.folderSizes }) },
    { label: "Dọn thư mục này…", disabled: !ops.can.create, run: () => dialogs.ask("cleanup", { session: rows.session! }) },
    { label: "Tìm file trùng…", disabled: atHome, run: () => dialogs.ask("duplicates", { path }) },
    { label: "Xem phẳng cả thư mục con", disabled: atHome, run: results.flatten },
    { label: "Mục có nhãn trong thư mục này", disabled: atHome, run: results.showLabelled },
    { label: "So sánh hai khung…", disabled: !dual.shown, run: compare },
    { label: "Trạng thái Git", checked: !!prefs.git, run: () => changePrefs({ git: !prefs.git }) },
    { label: "Cột lồng nhau", checked: !!prefs.miller, run: () => changePrefs({ miller: !prefs.miller }) },
  ];
}

/** Các nút của thanh lệnh sau những nút có sẵn. */
export function barEntries(app: AppApi): Command[] {
  const { prefs, changePrefs, dual, explorer: { searching, onMap, selected }, actions } = app;
  return [
    ...archiveEntries(app),
    ...shareEntries(app),
    ...(actions.canRenameMany ? [{ label: "Đổi tên nhiều…", run: actions.askRenameMany }] : []),
    ...(actions.canTerminal && !searching ? [{ label: "Terminal", run: actions.terminal }] : []),
    ...(dual.shown && selected.size
      ? [
          { label: "Chép ▶", run: () => dual.send(false) },
          { label: "Chuyển ▶", run: () => dual.send(true) },
        ]
      : []),
    ...(!onMap && !searching ? [{ label: dual.open ? "Một khung" : "Hai khung", run: dual.toggle }] : []),
    { label: prefs.details ? "Ẩn chi tiết" : "Hiện chi tiết", run: () => changePrefs({ details: !prefs.details }) },
  ];
}

/** Các menu của thanh lệnh. */
export function barMenus(app: AppApi): { label: string; entries: Entry[] }[] {
  if (app.explorer.onMap) return [];
  const sends = shareEntries(app).length ? sendEntries(app) : [];
  return [
    ...(sends.length ? [{ label: "Gửi đến", entries: sends }] : []),
    { label: "Chọn", entries: pickEntries(app) },
    { label: "Kiểu xem", entries: viewEntries(app) },
  ];
}

/** Lệnh của app trong menu chuột phải của các mục `ids`. */
export function itemEntries(app: AppApi, session: number, ids: number[]): Entry[] {
  const { ipc, explorer: { rows, searching, tabFor, newWindow, setEditing, failed }, actions: { ops, inZip, open, withFolder, pinned } } = app;
  const one = ids.length === 1 ? rows.find(ids[0]) : undefined;
  return [
    ...(one ? [{ id: "open", label: "Mở", icon: "open", keys: "Enter", run: () => open(one) } as const] : []),
    ...(one?.kind === "folder"
      ? ([
          { id: "newTab", label: "Mở trong tab mới", icon: "open", run: () => withFolder(one, tabFor) },
          { id: "newWindow", label: "Mở trong cửa sổ mới", icon: "apps", run: () => withFolder(one, newWindow) },
          { id: "pin", label: "Ghim vào cột trái", icon: "home", run: () => withFolder(one, (full) => void ipc.pin(full).then(pinned, failed)) },
        ] as Entry[])
      : []),
    ...(one?.kind === "file"
      ? ([{ id: "favorite", label: "Thêm vào Yêu thích", icon: "home", run: () => void ipc.rowPath(session, one.id).then(ipc.favorite).catch(failed) }] as Entry[])
      : []),
    ...(one ? (["-"] as Entry[]) : []),
    { id: "cut", label: "Cắt", icon: "cut", keys: "Ctrl X", run: () => ops.copy(true, ids) },
    { id: "copy", label: "Sao chép", icon: "copy", keys: "Ctrl C", run: () => ops.copy(false, ids) },
    ...(one?.kind === "folder" && !searching ? [{ id: "pasteInto", label: "Dán vào thư mục này", icon: "paste", run: () => ops.paste(one.id) } as const] : []),
    "-",
    ...(one ? [{ id: "rename", label: "Đổi tên", icon: "rename", keys: "F2", run: () => setEditing(one.id) } as const] : []),
    ...(searching
      ? []
      : ([
          { id: "compress", label: "Nén thành ZIP", run: () => ops.compress(ids) },
          ...((one && isArchive(one.ext)) || inZip
            ? [{ id: "extract", label: inZip ? "Giải nén mục đã chọn" : "Giải nén tất cả", run: () => ops.extract(ids) }]
            : []),
        ] as Entry[])),
    { id: "delete", label: "Xóa", icon: "trash", keys: "Delete", run: () => ops.remove(ids) },
  ];
}

/** Mọi lệnh của bảng lệnh. */
export function paletteCommands(app: AppApi): Command[] {
  const { ipc, prefs, changePrefs, setSettingsOpen, dual, labels, shelf, explorer, actions } = app;
  const {
    path, atHome, onMap, searching, selected, view, history, canReopen,
    newTab, closeActiveTab, reopenTab, newWindow, up, back, forward, reload, request, go, search, show, toggleHidden, failed,
  } = explorer;
  const { ops, userCommands, canRenameMany, canTerminal, startRename, askRenameMany, askConvert, copyPaths, queuePaste, runUserCommand, terminal } = actions;
  // Trang không nằm trên ổ nào (Trang chủ, mạng) thì là ổ C.
  const drive = `${/^[a-z]:/i.exec(path)?.[0] ?? "C:"}\\`.toUpperCase();
  const files: Command[] = atHome
    ? []
    : [
        { label: "Thư mục mới", keys: "Ctrl Shift N", disabled: !ops.can.create, run: () => ops.create(true) },
        { label: "Tệp văn bản mới", disabled: !ops.can.create, run: () => ops.create(false) },
        { label: "Cắt", keys: "Ctrl X", disabled: !ops.can.edit, run: () => ops.copy(true) },
        { label: "Sao chép", keys: "Ctrl C", disabled: !ops.can.edit, run: () => ops.copy(false) },
        { label: "Dán", keys: "Ctrl V", disabled: !ops.can.paste, run: () => ops.paste() },
        { label: "Đổi tên", keys: "F2", disabled: !ops.can.rename, run: startRename },
        { label: "Đổi tên nhiều mục", disabled: !canRenameMany, run: askRenameMany },
        { label: "Xóa", keys: "Delete", disabled: !ops.can.edit, run: () => ops.remove() },
        { label: "Hoàn tác", keys: "Ctrl Z", run: ops.undo },
        { label: "Làm lại", keys: "Ctrl Y", run: ops.redo },
        { label: "Chép đường dẫn", keys: "Ctrl Shift C", disabled: onMap || !selected.size, run: copyPaths },
        { label: "Thêm vào giá tạm", disabled: onMap || !selected.size, run: shelf.add },
        ...LABELS.map(([color, name]) => ({ label: `Nhãn: ${name}`, disabled: onMap || !selected.size, run: () => labels.set(color) })),
        { label: "Bỏ nhãn", disabled: onMap || !selected.size, run: () => labels.set(null) },
        { label: "Dán vào hàng đợi", keys: "Ctrl Shift V", disabled: searching, run: queuePaste },
        { label: "Đổi định dạng và cỡ ảnh…", disabled: onMap || !selected.size, run: askConvert },
        ...userCommands.map((c) => ({ label: `Chạy: ${c.name}`, run: () => runUserCommand(c.name) })),
        { label: dual.open ? "Đóng khung thứ hai" : "Hai khung cạnh nhau", keys: "Ctrl Shift D", run: dual.toggle },
        { label: "Mở Terminal tại đây", disabled: !canTerminal, run: terminal },
        { label: "Tìm trong thư mục con", keys: "Ctrl K", run: search },
        { label: "Lọc thư mục đang xem", keys: "Ctrl F", run: () => request("filter") },
        ...archiveEntries(app),
        ...shareEntries(app),
        ...(pickEntries(app) as Command[]),
        ...(viewEntries(app).filter((v) => v !== "-") as Command[]).map((v) => ({ ...v, label: LAYOUT_NAMES.has(v.label) ? `Kiểu xem: ${v.label}` : v.label })),
        { label: "Bản đồ dung lượng", run: () => show("map") },
        { label: "Danh sách", run: () => show("list") },
        { label: view.showHidden ? "Ẩn file ẩn" : "Hiện file ẩn", run: () => toggleHidden() },
        { label: prefs.details ? "Ẩn khung chi tiết" : "Hiện khung chi tiết", keys: "Alt Shift P", run: () => changePrefs({ details: !prefs.details }) },
      ];
  const all: Command[] = [
    { label: "Tab mới", keys: "Ctrl T", run: () => newTab(path) },
    { label: "Đóng tab", keys: "Ctrl W", run: () => closeActiveTab() },
    { label: "Mở lại tab vừa đóng", keys: "Ctrl Shift T", disabled: !canReopen(), run: reopenTab },
    { label: "Cửa sổ mới", keys: "Ctrl N", run: () => newWindow(path) },
    { label: "Lên thư mục cha", keys: "Alt ↑", disabled: !parentOf(path), run: up },
    { label: "Quay lại", keys: "Alt ←", disabled: !history.canBack, run: back },
    { label: "Tiến tới", keys: "Alt →", disabled: !history.canForward, run: forward },
    { label: "Đọc lại", keys: "F5", run: reload },
    { label: "Đi tới đường dẫn", keys: "Ctrl L", run: () => request("address") },
    { label: "Trang chủ", run: () => go(HOME) },
    { label: "Thùng rác", run: () => go(BIN) },
    { label: "Thư viện ảnh", run: () => go(GALLERY) },
    { label: "Mạng", run: () => go(NET) },
    { label: `Giải phóng dung lượng ổ ${drive.slice(0, 2)}…`, run: () => app.dialogs.ask("freeSpace", { path: drive }) },
    ...files,
    { label: "Cài đặt", run: () => setSettingsOpen(true) },
    { label: "Toàn màn hình", keys: "F11", run: () => void ipc.toggleFullscreen().catch(failed) },
  ];
  // Phím đã đổi thì bảng lệnh ghi phím mới.
  return all.map((command) => {
    const action = ACTIONS.find(([, , standard]) => standard.replaceAll("+", " ") === command.keys);
    const mine = action && prefs.keys?.[action[0]];
    return mine ? { ...command, keys: mine.replaceAll("+", " ") } : command;
  });
}
