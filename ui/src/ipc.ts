import { fileName } from "./i18n";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import type { RenameItem } from "./ops/renamePlan";
import { Channel, invoke } from "@tauri-apps/api/core";

export type SortKey = "name" | "modified" | "created" | "size" | "type" | "dimensions" | "author";
export interface View {
  key: SortKey;
  desc: boolean;
  filter: string;
  showHidden: boolean;
  /** File hệ thống được bảo vệ; chỉ có tác dụng khi `showHidden`. */
  showSystem?: boolean;
  group?: SortKey;
}
export interface Row {
  id: number;
  name: string;
  ext: string;
  kind: "folder" | "file";
  size: number | null;
  modifiedMs: number;
  createdMs?: number;
  cloudOnly: boolean;
  /** Chỉ có với mục trong OneDrive. */
  sync?: "cloud" | "local" | "pinned" | null;
  /** Thư mục chứa, tính từ thư mục đang tìm. Chỉ có trong kết quả tìm kiếm. */
  folder?: string | null;
}
export interface Page {
  version: number;
  total: number;
  rows: Row[];
  groups?: Group[];
}
export interface Group {
  /** Nhóm theo loại thì là đuôi file; còn lại là chữ để hiện. */
  label: string;
  count: number;
}
/** Thư mục nhận: một dòng của bảng, một đường dẫn, hoặc thư mục đang mở. */
export interface DropTarget {
  session?: number;
  id?: number;
  path?: string;
}
export interface Dropping {
  type: "over" | "drop" | "leave";
  paths: string[];
  /** Theo điểm ảnh CSS của cửa sổ. */
  x: number;
  y: number;
}
export interface NewType {
  ext: string;
  label: string;
}
export interface Trashed {
  id: string;
  name: string;
  from: string;
  deletedMs: number;
  size: number;
  folder: boolean;
}
export interface FoundFile {
  name: string;
  folder: string;
  size: number;
  modifiedMs: number;
  isFolder: boolean;
}
export interface WindowsFound {
  files: FoundFile[];
  complete: boolean;
}
export interface ModelSettings {
  enabled: boolean;
  port: number;
  embed: string;
  chat: string;
}
/** Chỉ mục nền: thư mục được đọc trước và đã đọc được bao nhiêu. */
export interface IndexView {
  enabled: boolean;
  roots: string[];
  progress: { images: number; imagesTotal: number; documents: number; documentsTotal: number };
}
/** Loại rác trên ổ đĩa, không tính Thùng rác. */
export type Junk = "temp" | "thumbnails" | "shaders" | "internet" | "reports";
export interface FreeSpace {
  junk: { kind: Junk; bytes: number }[];
  /** Dung lượng Thùng rác của riêng ổ này. */
  bin: number;
  /** Ổ cài Windows. */
  system: boolean;
}
export interface Freed {
  bytes: number;
  /** Số file đang được dùng nên còn lại. */
  left: number;
  binError: string | null;
}
/** Luật tự sắp xếp: file trong `folder` khớp mọi điều kiện thì đề xuất chuyển vào `dest`. */
export interface SortRule {
  name: string;
  folder: string;
  ext: string;
  nameHas: string;
  textHas: string;
  fromSite: string;
  olderDays: number;
  dest: string;
}
/** Một file có lẽ bỏ được, theo bảng tổng kết thư mục. */
export interface RoundupItem {
  name: string;
  kind: "installer" | "duplicate" | "oldVersion" | "unused";
  size: number;
  modifiedMs: number;
  /** Lần cuối thấy file được tải về, sửa hay mở. */
  usedMs: number;
  /** File được giữ lại thay cho file này. */
  kept: string | null;
  /** Chương trình đã cài có vẻ từ bộ cài này. */
  program: string | null;
}
/** Loại file hay được chuyển từ thư mục đang mở tới cùng một chỗ. */
export interface Habit {
  exts: string[];
  dest: string;
  files: number;
  /** Số đợt chuyển. */
  times: number;
}
/** Thư mục lớn lên từ lần quét lúc `sinceMs`. */
export interface Growth {
  sinceMs: number;
  items: { path: string; size: number; before: number }[];
}
/** Ảnh gần giống theo nhóm; tấm nên giữ đứng đầu. */
export interface SimilarFound {
  groups: { path: string; size: number; width: number; height: number }[][];
  complete: boolean;
}
/** Các phiên bản của từng tài liệu; bản mới nhất đứng đầu. */
export interface VersionsFound {
  groups: { name: string; size: number; modifiedMs: number }[][];
}
/** `+` thêm, `-` bỏ, `…` đoạn được lược. */
export interface DiffLine {
  mark: string;
  text: string;
}
export interface NameSuggestion {
  id: number;
  name: string;
  suggested: string | null;
}
export interface CleanupItem {
  name: string;
  /** Thư mục con sẽ chuyển vào; null là đưa vào Thùng rác. */
  folder: string | null;
  reason: string;
  size: number;
}
export interface DuplicateFound {
  groups: { size: number; files: string[] }[];
  complete: boolean;
}
export type DiffStatus = "onlyLeft" | "onlyRight" | "newerLeft" | "newerRight" | "different";
export interface Comparison {
  diffs: { rel: string; status: DiffStatus; isFolder: boolean; leftSize: number | null; rightSize: number | null }[];
  complete: boolean;
}
export interface UserCommand {
  name: string;
  program: string;
  args: string;
}
export interface QueueState {
  done: number;
  total: number;
  paused: boolean;
  waiting: number;
}
type GitState = "modified" | "added" | "untracked" | "deleted" | "renamed" | "conflicted";
export interface GitStatus {
  branch: string;
  /** Theo tên viết thường của mục con. */
  entries: Record<string, GitState>;
}
export interface Summary {
  lines: string[];
  byModel: boolean;
}
export interface Props {
  title: string;
  tags: string;
  stars: number;
  comment: string;
}
export type DropEffect = "copy" | "move" | "link";

export interface Photo {
  name: string;
  folder: string;
  modifiedMs: number;
}

export interface ShellEntry {
  name: string;
  parsing: string;
  folder: boolean;
}
export interface Details {
  dimensions: string;
  author: string;
}
export interface SfeError {
  code: string;
  message: string;
}
export interface Theme {
  id: string;
  name: string;
  appearance: "light" | "dark";
  tokens: Record<string, string>;
}
export interface ThemeList {
  selected: string;
  themes: Theme[];
  problems: { file: string; issues: { path: string; message: string }[] }[];
}
export interface Manifest {
  api: number;
  id: string;
  name: string;
  version: string;
  entry: string;
  extensions: string[];
  maxBytes: number;
}
export interface AiView {
  enabled: boolean;
  roots: string[];
  /** Đường dẫn của sfe.exe để chép vào cấu hình MCP. */
  mcpCommand: string;
  /** Bản settings.json hỏng đã được giữ lại, nếu có. */
  broken?: string | null;
}
interface Drive {
  removable?: boolean;
  path: string;
  /** `null` khi không hỏi được, ví dụ ổ mạng hay ổ đĩa quang. */
  free: number | null;
  total: number | null;
}
export interface Folder {
  kind: "downloads" | "documents" | "desktop" | "pictures" | "music" | "videos" | "onedrive" | "cloud" | "home";
  name: string;
  path: string;
}
export interface Named {
  name: string;
  path: string;
}
export interface Places {
  folders: Folder[];
  pinned: { name: string; path: string }[];
  drives: Drive[];
  wsl: { name: string; path: string }[];
}
export interface HomeFile {
  name: string;
  path: string;
  /** Thư mục chứa. */
  folder: string;
}
export interface HomeFiles {
  favorites: HomeFile[];
  recent: HomeFile[];
}
export type ListEvent =
  | { type: "progress" | "done" | "changed"; version: number; total: number }
  | { type: "failed"; error: SfeError };
/** Một ô trên bản đồ. Ô `rest`, `free` mang `id` của thư mục chứa, nên không được mở hay đưa cho menu. */
export interface Tile {
  id: number;
  kind: "folder" | "file" | "rest" | "free";
  x: number;
  y: number;
  w: number;
  h: number;
  /** 1 với con trực tiếp của thư mục đang xem. */
  depth: number;
  name: string;
  ext: string;
  size: number;
  /** Số file; ở ô `rest` là số mục bị gộp. */
  files: number;
  unreadable: boolean;
}
export interface SpaceRow {
  id: number;
  name: string;
  ext: string;
  kind: "folder" | "file";
  size: number;
  files: number;
  modifiedMs: number;
  unreadable: boolean;
}
export interface TileRequest {
  focus: number;
  width: number;
  height: number;
  depth: number;
  filter: string;
}
export interface TileMap {
  version: number;
  /** Thư mục đang xem, dung lượng và số file tính sau lọc. */
  focus: SpaceRow;
  tiles: Tile[];
}
export interface SpaceOpened {
  session: number;
  focus: number;
  /** Lúc quét xong; `null` khi chưa xong. */
  scannedMs: number | null;
  /** Đã từng ngừng theo dõi sau lần quét, nên có thể sót thay đổi. */
  gap: boolean;
}
/** Số file và số byte là của cả vùng đã quét, không phải của thư mục đang xem. */
export type SpaceEvent =
  | { type: "progress"; version: number; files: number; bytes: number }
  | { type: "done" | "stopped"; version: number; files: number; bytes: number; unreadable: number }
  | { type: "changed"; version: number; files: number; bytes: number; unreadable: number; ids: number[] }
  | { type: "stale" }
  | { type: "failed"; error: SfeError };

export interface SearchView {
  query: string;
  key: SortKey;
  desc: boolean;
  showHidden: boolean;
}
export interface SearchStatus {
  version: number;
  total: number;
  /** Số mục khớp đang bị ẩn. */
  hidden: number;
  /** Số mục đã đọc trong thư mục đang tìm. */
  read: number;
  unreadable: number;
  phase: "reading" | "done" | "stopped";
  /** Kết quả có thể đã cũ. */
  stale: boolean;
  finishedMs: number | null;
}
export type SearchEvent = ({ type: "status" } & SearchStatus) | { type: "failed"; error: SfeError };
export interface SearchOpened {
  session: number;
  /** Số của lần đọc. `id` của một mục chỉ có nghĩa trong cùng một lần đọc. */
  tree: number;
  /** Đã từng ngừng theo dõi, nên có thể sót thay đổi. */
  gap: boolean;
  /** Câu tìm viết sai nên được coi như trống. */
  error: SfeError | null;
}

export interface OpSummary {
  message: string;
  /** Tên các mục mới nằm trong thư mục đích. */
  names: string[];
  undoable: boolean;
}
/** `delete`, `paste`, `rename`: người dùng chọn lệnh trong menu mà app tự chạy. */
export type MenuOutcome = "invoked" | "cancelled" | "delete" | "paste" | "rename";

/** Một mục trong menu của Windows. `id` là 0 thì không chạy được (vạch ngăn, menu con). */
export interface MenuItem {
  id: number;
  title: string;
  separator: boolean;
  disabled: boolean;
  checked: boolean;
  /** Ảnh PNG dạng `data:`. */
  icon: string | null;
  children: MenuItem[];
}
/** Các lệnh của app khác cho một menu; `token` để chạy lệnh trong đúng menu đó. */
export interface LoadedMenu {
  token: number;
  items: MenuItem[];
}

export interface Ipc {
  fileDelete(session: number, ids: number[]): Promise<OpSummary>;
  fileClipboard(session: number, ids: number[], cut: boolean): Promise<void>;
  fileRename(session: number, id: number, name: string): Promise<OpSummary>;
  fileNew(session: number, folder: boolean): Promise<OpSummary>;
  filePaste(session: number): Promise<OpSummary>;
  filePasteInto(session: number, id: number): Promise<OpSummary>;
  fileUndo(session: number): Promise<OpSummary>;
  spaceDelete(session: number, id: number): Promise<OpSummary>;
  spaceClipboard(session: number, id: number, cut: boolean): Promise<void>;
  /** `explicit`: thư mục được chỉ định bằng `--open`. */
  initialPath(): Promise<{ path: string; explicit: boolean }>;
  /** Những đường dẫn ổ đĩa không còn là thư mục. */
  missingDirs(paths: string[]): Promise<string[]>;
  newWindow(path: string): Promise<void>;
  pin(path: string): Promise<void>;
  unpin(path: string): Promise<void>;
  /** Đổi `%BIẾN%`, `shell:` trong chữ gõ ở thanh địa chỉ ra đường dẫn. */
  resolveAddress(text: string): Promise<string>;
  home(): Promise<HomeFiles>;
  favorite(path: string): Promise<void>;
  unfavorite(path: string): Promise<void>;
  openPath(path: string): Promise<void>;
  /** Ảnh `data:` của một mục; `null` khi Windows không vẽ được. */
  thumbnail(session: number, id: number, size: number, iconOnly: boolean): Promise<string | null>;
  itemDetails(session: number, id: number): Promise<Details | null>;
  /** Vị trí mục đầu tiên có tên bắt đầu bằng `prefix`, tìm vòng từ `from`. */
  fileRedo(session: number): Promise<OpSummary>;
  /** Đổi tên `ids` thành `name (1)`, `name (2)`…; `first` là mục đang gõ tên. */
  fileRenameMany(session: number, ids: number[], first: number, name: string): Promise<OpSummary>;
  renameItems(session: number, ids: number[]): Promise<RenameItem[]>;
  /** `names[i]` là tên mới của `ids[i]`. */
  fileRenameList(session: number, ids: number[], names: string[]): Promise<OpSummary>;
  newTypes(): Promise<NewType[]>;
  /** `label` là tên loại file đã dịch, để đặt tên cho file mới. */
  fileNewFrom(session: number, ext: string, label: string): Promise<OpSummary>;
  newShortcut(session: number): Promise<void>;
  filePasteAt(path: string): Promise<OpSummary>;
  spaceRename(session: number, id: number, name: string): Promise<OpSummary>;
  /** Các mục của thư mục đang mở đã được Cắt. */
  cutIds(session: number): Promise<number[]>;
  binList(): Promise<Trashed[]>;
  /** `network`, hay tên Shell đọc được (`\\máy`, `ftp://…`). */
  /** Điện thoại, máy ảnh đang cắm. */
  devices(): Promise<ShellEntry[]>;
  shellList(place: string): Promise<ShellEntry[]>;
  shellOpen(parsing: string): Promise<void>;
  /** Trả về thư mục đích. */
  shellCopyToDownloads(items: string[]): Promise<string>;
  /** Chép file trên clipboard vào nơi đang mở; trả về câu báo. */
  shellPaste(place: string): Promise<string>;
  mapDrive(connect: boolean): Promise<void>;
  isDefaultExplorer(): Promise<boolean>;
  setDefaultExplorer(on: boolean): Promise<void>;
  /** Bản mới hơn bản đang chạy, hỏi ở savvyfolder.com; `null` khi đang dùng bản mới nhất. */
  newerVersion(): Promise<string | null>;
  openHomePage(): Promise<void>;
  itemProps(session: number, id: number): Promise<Props | null>;
  setItemProps(session: number, id: number, props: Props): Promise<void>;
  /** Phần chữ của docx, xlsx, pptx. */
  officeText(session: number, id: number): Promise<string>;
  /** Tìm bằng bộ tìm kiếm của Windows; `path` là `null` thì tìm cả máy. */
  findWindows(query: string, path: string | null): Promise<WindowsFound>;
  findInImages(query: string, path: string): Promise<WindowsFound>;
  indexSettings(): Promise<IndexView>;
  setIndexSettings(enabled: boolean, roots: string[]): Promise<IndexView>;
  userCommands(): Promise<UserCommand[]>;
  /** Lệnh do extension đề xuất. */
  extensionCommands(): Promise<UserCommand[]>;
  setUserCommands(commands: UserCommand[]): Promise<void>;
  runUserCommand(session: number, ids: number[], name: string): Promise<void>;
  queueState(): Promise<QueueState | null>;
  queueControl(paused: boolean | null, cancel: boolean): Promise<void>;
  queuePaste(session: number): Promise<string>;
  gitStatus(path: string): Promise<GitStatus | null>;
  convertImages(session: number, ids: number[], format: string, maxSide: number): Promise<string>;
  labels(): Promise<Record<string, string>>;
  setLabels(session: number, ids: number[], color: string | null): Promise<void>;
  labelled(path: string, color: string | null): Promise<WindowsFound>;
  fileHashes(session: number, id: number): Promise<{ md5: string; sha256: string }>;
  findDuplicates(path: string): Promise<DuplicateFound>;
  deleteDuplicates(chosen: [number, number][]): Promise<OpSummary>;
  compareFolders(left: string, right: string): Promise<Comparison>;
  syncFolders(from: string, to: string, rels: string[]): Promise<OpSummary>;
  cleanupSuggest(session: number): Promise<CleanupItem[]>;
  cleanupApply(session: number, names: string[]): Promise<OpSummary>;
  suggestNames(session: number, ids: number[]): Promise<NameSuggestion[]>;
  findSimilar(path: string): Promise<SimilarFound>;
  similarThumb(group: number, index: number): Promise<string | null>;
  moveTargets(session: number, ids: number[]): Promise<string[]>;
  moveTo(session: number, ids: number[], dest: string): Promise<OpSummary>;
  findVersions(path: string): Promise<VersionsFound>;
  diffVersions(group: number, older: number, newer: number): Promise<{ lines: DiffLine[]; cut: boolean; identical: boolean }>;
  fileSource(session: number, id: number): Promise<{ url: string; site: string } | null>;
  sameSource(session: number, id: number): Promise<{ name: string; folder: string }[]>;
  sortRules(): Promise<SortRule[]>;
  setSortRules(rules: SortRule[]): Promise<void>;
  rulesPreview(session: number): Promise<CleanupItem[]>;
  roundupLook(session: number): Promise<RoundupItem[]>;
  roundupApply(session: number, names: string[]): Promise<OpSummary>;
  ruleHabits(session: number): Promise<Habit[]>;
  /** Tạo luật cho một thói quen. */
  acceptHabit(session: number, exts: string[], dest: string, name: string, nameHas: string): Promise<void>;
  declineHabit(session: number, exts: string[], dest: string): Promise<void>;
  rulesApply(session: number, names: string[]): Promise<OpSummary>;
  meaningSearch(query: string, path: string): Promise<WindowsFound>;
  summarize(session: number, id: number): Promise<Summary>;
  related(session: number, id: number): Promise<FoundFile[]>;
  modelSettings(): Promise<ModelSettings>;
  setModelSettings(settings: ModelSettings): Promise<void>;
  binRestore(ids: string[]): Promise<OpSummary>;
  binEmpty(): Promise<void>;
  zipCompress(session: number, ids: number[]): Promise<OpSummary>;
  /** Các file ZIP đang chọn, hoặc (đang ở trong ZIP) các mục đang chọn; `ids` rỗng là tất cả. */
  zipExtract(session: number, ids: number[]): Promise<OpSummary>;
  /** Mật khẩu cho file ZIP, giữ tới khi đóng app. */
  zipPassword(password: string): Promise<void>;
  /** Việc nén, giải nén đang chạy; `total` bằng 0 khi không biết trước. */
  zipProgress(): Promise<{ done: number; total: number } | null>;
  zipCancel(): Promise<void>;
  /** Xóa vĩnh viễn; hỏi người dùng trước khi gọi. */
  fileDestroy(session: number, ids: number[]): Promise<OpSummary>;
  fileDrop(paths: string[], target: DropTarget, effect?: DropEffect): Promise<OpSummary>;
  /** Nút chuột phải đang được giữ: lần kéo này thả xuống thì phải hỏi. */
  rightHeld(): Promise<boolean>;
  /** Ảnh trong thư mục Ảnh, mới nhất trước. */
  gallery(): Promise<Photo[]>;
  photoThumb(path: string): Promise<string | null>;
  /** File đang được kéo qua cửa sổ (`over`) hay vừa thả. Trả về hàm thôi nghe. */
  onDrop(handler: (drop: Dropping) => void): Promise<() => void>;
  findPrefix(session: number, prefix: string, from: number): Promise<number | null>;
  /** Tổng dung lượng; `null` khi trong đó có thư mục. */
  sizeOf(session: number, ids: number[]): Promise<number | null>;
  /** Thư mục con khớp chữ đang gõ dở. */
  suggest(text: string, showHidden: boolean): Promise<Named[]>;
  subfolders(path: string, showHidden: boolean): Promise<Named[]>;
  /** Thư mục mà lối tắt trỏ tới; `null` thì mở như một file. */
  linkFolder(session: number, id: number): Promise<string | null>;
  /** Tổng mọi file bên dưới một thư mục; `null` khi không tính được. */
  folderSize(session: number, id: number): Promise<number | null>;
  /** Cửa sổ lệnh ở thư mục của phiên. */
  openTerminal(session: number): Promise<void>;
  /** Đóng cửa sổ này. */
  closeWindow(): Promise<void>;
  toggleFullscreen(): Promise<void>;
  minimizeWindow(): Promise<void>;
  /** Phóng to, đang to thì thu về. */
  toggleMaximize(): Promise<void>;
  isMaximized(): Promise<boolean>;
  /** Mỗi bit là một chữ ổ đĩa đang có. */
  driveMask(): Promise<number>;
  /** Đưa mục ghim `path` tới chỗ của mục `before`. */
  movePin(path: string, before: string): Promise<void>;
  /** `pane`: mỗi khung giữ một thư mục đang mở; 0 là khung chính. */
  openDir(path: string, view: View, onEvent: (e: ListEvent) => void, pane?: number): Promise<number>;
  rows(session: number, start: number, len: number): Promise<Page>;
  setView(session: number, view: View): Promise<number>;
  rowPath(session: number, id: number): Promise<string>;
  showContextMenu(session: number, ids: number[]): Promise<MenuOutcome>;
  menuLoad(session: number, ids: number[]): Promise<LoadedMenu>;
  menuRun(session: number, ids: number[], token: number, item: number): Promise<MenuOutcome>;
  menuRelease(token: number): Promise<void>;
  fileProperties(session: number, ids: number[]): Promise<void>;
  shareItems(session: number, ids: number[]): Promise<void>;
  openWith(session: number, id: number): Promise<void>;
  /** Tên các đích của "Gửi đến". */
  sendTargets(): Promise<string[]>;
  sendTo(session: number, ids: number[], target: string): Promise<void>;
  showFolderMenu(session: number): Promise<MenuOutcome>;
  driveCommand(path: string, verb: "Eject" | "Format"): Promise<void>;
  driveRename(path: string, label: string): Promise<void>;
  freeSpaceScan(path: string): Promise<FreeSpace>;
  /** Xóa hẳn các loại đã chọn của ổ `path`. */
  freeSpaceClean(path: string, kinds: Junk[], bin: boolean): Promise<Freed>;
  /** Mở Disk Cleanup của Windows bằng quyền quản trị. */
  freeSpaceSystem(path: string): Promise<void>;
  openItem(session: number, id: number): Promise<void>;
  findIds(session: number, names: string[]): Promise<number[]>;
  /** `id` ở các vị trí `start..=end` theo thứ tự đang hiện. */
  idsIn(session: number, start: number, end: number): Promise<number[]>;
  /** Những `id` không bị bộ lọc hay chế độ ẩn file che mất. */
  visibleIds(session: number, ids: number[]): Promise<number[]>;
  namesOf(session: number, ids: number[]): Promise<string[]>;
  places(): Promise<Places>;
  extensionProblems(): Promise<ThemeList["problems"]>;
  startDrag(session: number, ids: number[]): Promise<"dropped" | "cancelled">;
  closeDir(session: number): Promise<void>;
  /** Tìm trong `path` và mọi cấp bên dưới. Phiên trả về dùng được với `rows`, `openItem`… */
  searchOpen(path: string, force: boolean, view: SearchView, onEvent: (e: SearchEvent) => void): Promise<SearchOpened>;
  searchSetView(session: number, view: SearchView): Promise<number>;
  searchStop(session: number): Promise<void>;
  themes(): Promise<ThemeList>;
  viewerFor(ext: string): Promise<Manifest | null>;
  readRange(session: number, id: number, offset: number, len: number): Promise<ArrayBuffer>;
  setTheme(id: string): Promise<void>;
  aiSettings(): Promise<AiView>;
  setAiEnabled(enabled: boolean): Promise<AiView>;
  addAiRoot(path: string): Promise<AiView>;
  removeAiRoot(path: string): Promise<AiView>;
  /** Sự kiện có thể tới trước khi lời hứa này xong. */
  spaceOpen(path: string, force: boolean, onEvent: (e: SpaceEvent) => void): Promise<SpaceOpened>;
  spaceTiles(session: number, request: TileRequest): Promise<TileMap>;
  spaceRow(session: number, id: number): Promise<SpaceRow>;
  spacePath(session: number, id: number): Promise<string>;
  spaceMenu(session: number, id: number): Promise<MenuOutcome>;
  spaceMenuLoad(session: number, id: number): Promise<LoadedMenu>;
  spaceMenuRun(session: number, id: number, token: number, item: number): Promise<MenuOutcome>;
  spaceProperties(session: number, id: number): Promise<void>;
  spaceOpenItem(session: number, id: number): Promise<void>;
  spaceStop(session: number): Promise<void>;
  spaceGrowth(session: number): Promise<Growth | null>;
  spaceClose(): Promise<void>;
}

export const tauriIpc: Ipc = {
  fileDelete: (session, ids) => invoke("file_delete", { session, ids }),
  fileClipboard: (session, ids, cut) => invoke("file_clipboard", { session, ids, cut }),
  fileRename: (session, id, name) => invoke("file_rename", { session, id, name }),
  fileNew: (session, folder) => invoke("file_new", { session, folder, name: fileName(folder ? "Thư mục mới" : "Tệp mới") }),
  filePaste: (session) => invoke("file_paste", { session }),
  filePasteInto: (session, id) => invoke("file_paste_into", { session, id }),
  fileUndo: (session) => invoke("file_undo", { session }),
  spaceDelete: (session, id) => invoke("space_delete", { session, id }),
  spaceClipboard: (session, id, cut) => invoke("space_clipboard", { session, id, cut }),
  initialPath: () => invoke("initial_path"),
  missingDirs: (paths) => invoke("missing_dirs", { paths }),
  newWindow: (path) => invoke("new_window", { path }),
  pin: (path) => invoke("pin", { path }),
  unpin: (path) => invoke("unpin", { path }),
  resolveAddress: (text) => invoke("resolve_address", { text }),
  home: () => invoke("home"),
  favorite: (path) => invoke("favorite", { path }),
  unfavorite: (path) => invoke("unfavorite", { path }),
  openPath: (path) => invoke("open_path", { path }),
  thumbnail: (session, id, size, iconOnly) => invoke("thumbnail", { session, id, size, iconOnly }),
  itemDetails: (session, id) => invoke("item_details", { session, id }),
  fileRedo: (session) => invoke("file_redo", { session }),
  fileRenameMany: (session, ids, first, name) => invoke("file_rename_many", { session, ids, first, name }),
  renameItems: (session, ids) => invoke("rename_items", { session, ids }),
  fileRenameList: (session, ids, names) => invoke("file_rename_list", { session, ids, names }),
  newTypes: () => invoke("new_types"),
  fileNewFrom: (session, ext, label) => invoke("file_new_from", { session, ext, name: fileName("{0} mới", label) }),
  newShortcut: (session) => invoke("new_shortcut", { session, name: fileName("Lối tắt mới") }),
  filePasteAt: (path) => invoke("file_paste_at", { path }),
  spaceRename: (session, id, name) => invoke("space_rename", { session, id, name }),
  cutIds: (session) => invoke("cut_ids", { session }),
  binList: () => invoke("bin_list"),
  devices: () => invoke("devices"),
  shellList: (place) => invoke("shell_list", { place }),
  shellOpen: (parsing) => invoke("shell_open", { parsing }),
  shellCopyToDownloads: (items) => invoke("shell_copy_to_downloads", { items }),
  shellPaste: (place) => invoke("shell_paste", { place }),
  mapDrive: (connect) => invoke("map_drive", { connect }),
  isDefaultExplorer: () => invoke("is_default_explorer"),
  setDefaultExplorer: (on) => invoke("set_default_explorer", { on }),
  newerVersion: () => invoke("newer_version"),
  openHomePage: () => invoke("open_home_page"),
  itemProps: (session, id) => invoke("item_props", { session, id }),
  setItemProps: (session, id, props) => invoke("set_item_props", { session, id, props }),
  officeText: (session, id) => invoke("office_text", { session, id }),
  findWindows: (query, path) => invoke("find_windows", { query, path }),
  cleanupSuggest: (session) => invoke("cleanup_suggest", { session }),
  cleanupApply: (session, names) => invoke("cleanup_apply", { session, names }),
  suggestNames: (session, ids) => invoke("suggest_names", { session, ids }),
  findSimilar: (path) => invoke("find_similar", { path }),
  similarThumb: (group, index) => invoke("similar_thumb", { group, index }),
  moveTargets: (session, ids) => invoke("move_targets", { session, ids }),
  moveTo: (session, ids, dest) => invoke("move_to", { session, ids, dest }),
  findVersions: (path) => invoke("find_versions", { path }),
  diffVersions: (group, older, newer) => invoke("diff_versions", { group, older, newer }),
  fileSource: (session, id) => invoke("file_source", { session, id }),
  sameSource: (session, id) => invoke("same_source", { session, id }),
  sortRules: () => invoke("sort_rules"),
  setSortRules: (rules) => invoke("set_sort_rules", { rules }),
  rulesPreview: (session) => invoke("rules_preview", { session }),
  roundupLook: (session) => invoke("roundup_look", { session }),
  roundupApply: (session, names) => invoke("roundup_apply", { session, names }),
  ruleHabits: (session) => invoke("rule_habits", { session }),
  acceptHabit: (session, exts, dest, name, nameHas) => invoke("accept_habit", { session, exts, dest, name, nameHas }),
  declineHabit: (session, exts, dest) => invoke("decline_habit", { session, exts, dest }),
  rulesApply: (session, names) => invoke("rules_apply", { session, names }),
  userCommands: () => invoke("user_commands"),
  extensionCommands: () => invoke("extension_commands"),
  setUserCommands: (commands) => invoke("set_user_commands", { commands }),
  runUserCommand: (session, ids, name) => invoke("run_user_command", { session, ids, name }),
  queueState: () => invoke("queue_state"),
  queueControl: (paused, cancel) => invoke("queue_control", { paused, cancel }),
  queuePaste: (session) => invoke("queue_paste", { session }),
  gitStatus: (path) => invoke("git_status", { path }),
  convertImages: (session, ids, format, maxSide) => invoke("convert_images", { session, ids, format, maxSide }),
  labels: () => invoke("labels"),
  setLabels: (session, ids, color) => invoke("set_labels", { session, ids, color }),
  labelled: (path, color) => invoke("labelled", { path, color }),
  fileHashes: (session, id) => invoke("file_hashes", { session, id }),
  findDuplicates: (path) => invoke("find_duplicates", { path }),
  deleteDuplicates: (chosen) => invoke("delete_duplicates", { chosen }),
  compareFolders: (left, right) => invoke("compare_folders", { left, right }),
  syncFolders: (from, to, rels) => invoke("sync_folders", { from, to, rels }),
  findInImages: (query, path) => invoke("find_in_images", { query, path }),
  indexSettings: () => invoke("index_settings"),
  setIndexSettings: (enabled, roots) => invoke("set_index_settings", { enabled, roots }),
  meaningSearch: (query, path) => invoke("meaning_search", { query, path }),
  summarize: (session, id) => invoke("summarize_item", { session, id }),
  related: (session, id) => invoke("related_items", { session, id }),
  modelSettings: () => invoke("model_settings"),
  setModelSettings: (settings) => invoke("set_model_settings", { settings }),
  binRestore: (ids) => invoke("bin_restore", { ids }),
  binEmpty: () => invoke("bin_empty"),
  zipCompress: (session, ids) => invoke("zip_compress", { session, ids }),
  zipExtract: (session, ids) => invoke("zip_extract", { session, ids }),
  zipPassword: (password) => invoke("zip_password", { password }),
  zipProgress: () => invoke("zip_progress"),
  zipCancel: () => invoke("zip_cancel"),
  fileDestroy: (session, ids) => invoke("file_destroy", { session, ids }),
  fileDrop: (paths, target, effect) => invoke("file_drop", { paths, path: null, session: null, id: null, effect, linkName: fileName("{0} - Lối tắt"), ...target }),
  rightHeld: () => invoke("right_held"),
  gallery: () => invoke("gallery"),
  photoThumb: (path) => invoke("photo_thumb", { path }),
  onDrop: (handler) => {
    // Đường dẫn chỉ có lúc vào và lúc thả; lúc rê qua thì giữ lại của lúc vào.
    let paths: string[] = [];
    return getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type === "leave") return handler({ type: "leave", paths, x: 0, y: 0 });
      if (payload.type !== "over") paths = payload.paths;
      const { x, y } = payload.position;
      handler({ type: payload.type === "drop" ? "drop" : "over", paths, x: x / devicePixelRatio, y: y / devicePixelRatio });
    });
  },
  findPrefix: (session, prefix, from) => invoke("find_prefix", { session, prefix, from }),
  sizeOf: (session, ids) => invoke("size_of", { session, ids }),
  suggest: (text, showHidden) => invoke("suggest", { text, showHidden }),
  subfolders: (path, showHidden) => invoke("subfolders", { path, showHidden }),
  linkFolder: (session, id) => invoke("link_folder", { session, id }),
  folderSize: (session, id) => invoke("folder_size", { session, id }),
  openTerminal: (session) => invoke("open_terminal", { session }),
  closeWindow: () => invoke("close_window"),
  toggleFullscreen: () => invoke("toggle_fullscreen"),
  minimizeWindow: () => invoke("minimize_window"),
  toggleMaximize: () => invoke("toggle_maximize"),
  isMaximized: () => invoke("is_maximized"),
  driveMask: () => invoke("drive_mask"),
  movePin: (path, before) => invoke("move_pin", { path, before }),
  openDir(path, view, onEvent, pane) {
    const channel = new Channel<ListEvent>();
    channel.onmessage = onEvent;
    return invoke("open_dir", { path, view, onEvent: channel, pane });
  },
  rows: (session, start, len) => invoke("rows", { session, start, len }),
  setView: (session, view) => invoke("set_view", { session, view }),
  rowPath: (session, id) => invoke("row_path", { session, id }),
  showContextMenu: (session, ids) => invoke("show_context_menu", { session, ids }),
  menuLoad: (session, ids) => invoke("menu_load", { session, ids }),
  menuRun: (session, ids, token, item) => invoke("menu_run", { session, ids, token, item }),
  menuRelease: (token) => invoke("menu_release", { token }),
  fileProperties: (session, ids) => invoke("file_properties", { session, ids }),
  shareItems: (session, ids) => invoke("share_items", { session, ids }),
  openWith: (session, id) => invoke("open_with", { session, id }),
  sendTargets: () => invoke("send_targets"),
  sendTo: (session, ids, target) => invoke("send_to", { session, ids, target }),
  showFolderMenu: (session) => invoke("show_folder_menu", { session }),
  driveCommand: (path, verb) => invoke("drive_command", { path, verb }),
  driveRename: (path, label) => invoke("drive_rename", { path, label }),
  freeSpaceScan: (path) => invoke("free_space_scan", { path }),
  freeSpaceClean: (path, kinds, bin) => invoke("free_space_clean", { path, kinds, bin }),
  freeSpaceSystem: (path) => invoke("free_space_system", { path }),
  openItem: (session, id) => invoke("open_item", { session, id }),
  findIds: (session, names) => invoke("find_ids", { session, names }),
  idsIn: (session, start, end) => invoke("ids_in", { session, start, end }),
  visibleIds: (session, ids) => invoke("visible_ids", { session, ids }),
  namesOf: (session, ids) => invoke("names_of", { session, ids }),
  places: () => invoke("places"),
  extensionProblems: () => invoke("extension_problems"),
  startDrag: (session, ids) => invoke("start_drag", { session, ids }),
  closeDir: (session) => invoke("close_dir", { session }),
  searchOpen(path, force, view, onEvent) {
    const channel = new Channel<SearchEvent>();
    channel.onmessage = onEvent;
    return invoke("search_open", { path, force, view, onEvent: channel });
  },
  searchSetView: (session, view) => invoke("search_set_view", { session, view }),
  searchStop: (session) => invoke("search_stop", { session }),
  themes: () => invoke("themes"),
  viewerFor: (ext) => invoke("viewer_for", { ext }),
  readRange: (session, id, offset, len) => invoke("read_range", { session, id, offset, len }),
  setTheme: (id) => invoke("set_theme", { id }),
  aiSettings: () => invoke("ai_settings"),
  setAiEnabled: (enabled) => invoke("set_ai_enabled", { enabled }),
  addAiRoot: (path) => invoke("add_ai_root", { path }),
  removeAiRoot: (path) => invoke("remove_ai_root", { path }),
  spaceOpen(path, force, onEvent) {
    const channel = new Channel<SpaceEvent>();
    channel.onmessage = onEvent;
    return invoke("space_open", { path, force, onEvent: channel });
  },
  spaceTiles: (session, request) => invoke("space_tiles", { session, request }),
  spaceRow: (session, id) => invoke("space_row", { session, id }),
  spacePath: (session, id) => invoke("space_path", { session, id }),
  spaceMenu: (session, id) => invoke("space_menu", { session, id }),
  spaceMenuLoad: (session, id) => invoke("space_menu_load", { session, id }),
  spaceMenuRun: (session, id, token, item) => invoke("space_menu_run", { session, id, token, item }),
  spaceProperties: (session, id) => invoke("space_properties", { session, id }),
  spaceOpenItem: (session, id) => invoke("space_open_item", { session, id }),
  spaceStop: (session) => invoke("space_stop", { session }),
  spaceGrowth: (session) => invoke("space_growth", { session }),
  spaceClose: () => invoke("space_close"),
};
