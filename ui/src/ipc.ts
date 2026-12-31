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
  /** Protected system files; only takes effect when `showHidden` is enabled. */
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
  /** Present only for items in OneDrive. */
  sync?: "cloud" | "local" | "pinned" | null;
  /** Parent folder relative to the search root. Present only in search results. */
  folder?: string | null;
}
export interface Page {
  version: number;
  total: number;
  rows: Row[];
  groups?: Group[];
}
export interface Group {
  /** File extension when grouping by type; otherwise display text. */
  label: string;
  count: number;
}
/** Target folder: a table row, a path, or the currently open folder. */
export interface DropTarget {
  session?: number;
  id?: number;
  path?: string;
}
export interface Dropping {
  type: "over" | "drop" | "leave";
  paths: string[];
  /** In CSS pixels of the window. */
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
/** Background index: pre-read folders and how much has been read. */
export interface IndexView {
  enabled: boolean;
  roots: string[];
  progress: { images: number; imagesTotal: number; documents: number; documentsTotal: number };
}
/** Drive cleanup category, excluding the Recycle Bin. */
export type Junk = "temp" | "thumbnails" | "shaders" | "internet" | "chrome" | "edge" | "firefox" | "reports";
export interface FreeSpace {
  /** `running`: the browser owning this cache is open. */
  junk: { kind: Junk; bytes: number; running: boolean }[];
  /** Recycle Bin size for this drive only. */
  bin: number;
  /** Windows system drive. */
  system: boolean;
}
export interface Freed {
  bytes: number;
  /** Number of in-use files left behind. */
  left: number;
  binError: string | null;
}
/** Auto-sort rule: files in `folder` matching all conditions are suggested to move to `dest`. */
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
/** A file that can probably be removed, from the folder roundup. */
export interface RoundupItem {
  name: string;
  kind: "installer" | "duplicate" | "oldVersion" | "unused";
  size: number;
  modifiedMs: number;
  /** Last time the file was seen downloaded, modified, or opened. */
  usedMs: number;
  /** File kept in place of this one. */
  kept: string | null;
  /** Installed program that appears to come from this installer. */
  program: string | null;
}
/** File type frequently moved from the current folder to the same destination. */
export interface Habit {
  exts: string[];
  dest: string;
  files: number;
  /** Number of move batches. */
  times: number;
}
/** Folder that grew since the scan at `sinceMs`. */
export interface Growth {
  sinceMs: number;
  items: { path: string; size: number; before: number }[];
}
/** Grouped similar pictures; the recommended one to keep comes first. */
export interface SimilarFound {
  groups: { path: string; size: number; width: number; height: number }[][];
  complete: boolean;
}
/** Space taken by files with one extension; `ext` is empty for files without one. */
export interface ExtTotal {
  ext: string;
  size: number;
  files: number;
}
/** Pictures that look blurry or too dark. */
export interface PoorPhotosFound {
  photos: { path: string; size: number; dark: boolean }[];
  complete: boolean;
}
export interface InstalledApp {
  id: string;
  name: string;
  publisher: string;
  version: string;
  size: number | null;
}
export interface PerformanceView {
  /** Running apps, busiest first, plus sleeping ones that are not running (`bytes` is 0). */
  apps: { exe: string; name: string; bytes: number; cpu: number; sleeping: boolean }[];
  /** `locked`: applies to every user, so only an administrator can change it. */
  startup: { id: string; name: string; command: string; enabled: boolean; locked: boolean }[];
}
/** Versions of each document; newest version first. */
export interface VersionsFound {
  groups: { name: string; size: number; modifiedMs: number }[][];
}
/** `+` added, `-` removed, `…` omitted section. */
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
  /** Subfolder to move into; null moves to the Recycle Bin. */
  folder: string | null;
  reason: string;
  size: number;
}
export interface DuplicateFound {
  groups: { size: number; files: string[] }[];
  complete: boolean;
}
export type CompareSide = "left" | "right";
export type DiffStatus = "same" | "onlyLeft" | "onlyRight" | "newerLeft" | "newerRight" | "different" | "unknown";
export interface ComparedItem {
  name: string;
  isFolder: boolean;
  size: number;
}
export interface Comparison {
  diffs: { rel: string; status: DiffStatus; isFolder: boolean; leftSize: number | null; rightSize: number | null; leftModifiedMs: number | null; rightModifiedMs: number | null }[];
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
  /** Keyed by lowercase child item name. */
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
  /** Page that compares two files or two folders. */
  compare?: { entry: string; maxBytes: number } | null;
}
export interface AiView {
  enabled: boolean;
  roots: string[];
  /** Path to sfe.exe to copy into MCP config. */
  mcpCommand: string;
  /** Backed-up corrupted settings.json, if any. */
  broken?: string | null;
}
interface Drive {
  removable?: boolean;
  path: string;
  /** `null` when unavailable, e.g. network or optical drives. */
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
  /** Parent folder. */
  folder: string;
  /** When it was last opened; `null` for Favorites. */
  openedMs: number | null;
}
export interface HomeFiles {
  favorites: HomeFile[];
  recent: HomeFile[];
}
export type ListEvent =
  | { type: "progress" | "done" | "changed"; version: number; total: number }
  | { type: "failed"; error: SfeError };
/**
 * A tile on the space map. `rest` and `free` tiles carry the parent folder's `id`, so never open
 * them or pass them to context menus.
 */
export interface Tile {
  id: number;
  kind: "folder" | "file" | "rest" | "free";
  x: number;
  y: number;
  w: number;
  h: number;
  /** 1 for direct children of the current folder. */
  depth: number;
  name: string;
  ext: string;
  size: number;
  /** File count; on `rest` tiles, the number of merged items. */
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
  /** Current folder; size and file count are computed after filtering. */
  focus: SpaceRow;
  tiles: Tile[];
}
export interface SpaceOpened {
  session: number;
  focus: number;
  /** Timestamp when the scan finished; `null` while still running. */
  scannedMs: number | null;
  /** Watching was interrupted after the scan, so changes may have been missed. */
  gap: boolean;
}
/** File count and bytes cover the whole scanned tree, not just the current folder. */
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
  /** Number of matching hidden items. */
  hidden: number;
  /** Number of items scanned in the search root. */
  read: number;
  unreadable: number;
  phase: "reading" | "done" | "stopped";
  /** Results may be stale. */
  stale: boolean;
  finishedMs: number | null;
}
export type SearchEvent = ({ type: "status" } & SearchStatus) | { type: "failed"; error: SfeError };
export interface SearchOpened {
  session: number;
  /** Read generation number. An item's `id` is only valid within the same generation. */
  tree: number;
  /** Watching was interrupted, so changes may have been missed. */
  gap: boolean;
  /** Invalid search query, treated as empty. */
  error: SfeError | null;
}

export interface OpSummary {
  message: string;
  /** Names of the new items in the destination folder. */
  names: string[];
  undoable: boolean;
}
/** `delete`, `paste`, `rename`: user picked a menu command handled by the app itself. */
export type MenuOutcome = "invoked" | "cancelled" | "delete" | "paste" | "rename";

/** An entry in the Windows context menu. `id` of 0 is non-invocable (separator, submenu). */
export interface MenuItem {
  id: number;
  title: string;
  separator: boolean;
  disabled: boolean;
  checked: boolean;
  /** PNG image as a `data:` URL. */
  icon: string | null;
  children: MenuItem[];
}
/** Third-party shell commands for a menu; `token` invokes a command in that specific menu. */
export interface LoadedMenu {
  token: number;
  items: MenuItem[];
}

/** `canInstall`: this copy came from the installer, so it can update itself. */
export type NewVersion = { version: string; canInstall: boolean };

export type WebSite = "google" | "onedrive" | "dropbox" | "mega" | "terabox";
export interface WebArea {
  x: number;
  y: number;
  width: number;
  height: number;
  /** Corner radius. */
  radius: number;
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
  /** `explicit`: folder passed via `--open`. */
  initialPath(): Promise<{ path: string; explicit: boolean }>;
  /** Paths on disk that are no longer folders. */
  missingDirs(paths: string[]): Promise<string[]>;
  newWindow(path: string): Promise<void>;
  pin(path: string): Promise<void>;
  unpin(path: string): Promise<void>;
  /** Expand `%VAR%` and `shell:` typed in the address bar into a path. */
  resolveAddress(text: string): Promise<string>;
  home(): Promise<HomeFiles>;
  /** Only draws files `home` has listed. */
  homeThumb(path: string, size: number, iconOnly: boolean): Promise<string | null>;
  /** Removes a file from Windows' recent list; the file itself stays. */
  forgetRecent(path: string): Promise<void>;
  favorite(path: string): Promise<void>;
  unfavorite(path: string): Promise<void>;
  openPath(path: string): Promise<void>;
  /** `data:` image for an item; `null` if Windows cannot render it. */
  thumbnail(session: number, id: number, size: number, iconOnly: boolean): Promise<string | null>;
  itemDetails(session: number, id: number): Promise<Details | null>;
  /** Index of the first item whose name starts with `prefix`, wrapping around from `from`. */
  fileRedo(session: number): Promise<OpSummary>;
  /** Rename `ids` to `name (1)`, `name (2)`…; `first` is the item being edited. */
  fileRenameMany(session: number, ids: number[], first: number, name: string): Promise<OpSummary>;
  renameItems(session: number, ids: number[]): Promise<RenameItem[]>;
  /** `names[i]` is the new name for `ids[i]`. */
  fileRenameList(session: number, ids: number[], names: string[]): Promise<OpSummary>;
  newTypes(): Promise<NewType[]>;
  /** `label` is the localized file type name used to name the new file. */
  fileNewFrom(session: number, ext: string, label: string): Promise<OpSummary>;
  newShortcut(session: number): Promise<void>;
  filePasteAt(path: string): Promise<OpSummary>;
  spaceRename(session: number, id: number, name: string): Promise<OpSummary>;
  /** Items in the current folder that have been cut. */
  cutIds(session: number): Promise<number[]>;
  binList(): Promise<Trashed[]>;
  /** `network`, or a Shell-readable name (`\\server`, `ftp://…`). */
  /** Connected phones and cameras. */
  devices(): Promise<ShellEntry[]>;
  shellList(place: string): Promise<ShellEntry[]>;
  shellOpen(parsing: string): Promise<void>;
  /** Returns the destination folder. */
  shellCopyToDownloads(items: string[]): Promise<string>;
  /** Copy files from the clipboard into the current location; returns a status message. */
  shellPaste(place: string): Promise<string>;
  mapDrive(connect: boolean): Promise<void>;
  isDefaultExplorer(): Promise<boolean>;
  setDefaultExplorer(on: boolean): Promise<void>;
  /** Newer release than the running one from savvyfolder.com; `null` if up to date. */
  newerVersion(): Promise<NewVersion | null>;
  /** Download, verify, and run the installer; the app closes and reopens as the new version. */
  installUpdate(closePages: boolean): Promise<void>;
  /** Stop the download; `installUpdate` then rejects. */
  cancelUpdate(): Promise<void>;
  openHomePage(): Promise<void>;
  /** Place a website over the main pane, in physical pixels; opens it the first time. */
  webShow(site: WebSite, area: WebArea): Promise<void>;
  webHide(site: WebSite): Promise<void>;
  webClose(site: WebSite): Promise<void>;
  webReload(site: WebSite): Promise<void>;
  itemProps(session: number, id: number): Promise<Props | null>;
  setItemProps(session: number, id: number, props: Props): Promise<void>;
  /** Text content of docx, xlsx, and pptx files. */
  officeText(session: number, id: number): Promise<string>;
  /** Search via Windows Search; searches the whole PC when `path` is `null`. */
  findWindows(query: string, path: string | null): Promise<WindowsFound>;
  findInImages(query: string, path: string): Promise<WindowsFound>;
  indexSettings(): Promise<IndexView>;
  setIndexSettings(enabled: boolean, roots: string[]): Promise<IndexView>;
  userCommands(): Promise<UserCommand[]>;
  /** Command suggested by an extension. */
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
  comparer(): Promise<Manifest | null>;
  /** Fails unless both are files or both are folders. */
  comparePair(left: string, right: string): Promise<[ComparedItem, ComparedItem]>;
  compareFolders(left: string, right: string, content: boolean): Promise<Comparison>;
  /** Stop a running folder comparison. */
  compareStop(): Promise<void>;
  /** `rel` is empty when `root` is the file itself. */
  readCompared(root: string, rel: string, offset: number, len: number): Promise<ArrayBuffer>;
  syncFolders(from: string, to: string, rels: string[]): Promise<OpSummary>;
  cleanupSuggest(session: number): Promise<CleanupItem[]>;
  cleanupApply(session: number, names: string[]): Promise<OpSummary>;
  suggestNames(session: number, ids: number[]): Promise<NameSuggestion[]>;
  findSimilar(path: string): Promise<SimilarFound>;
  similarThumb(group: number, index: number): Promise<string | null>;
  findPoorPhotos(path: string): Promise<PoorPhotosFound>;
  poorPhotoThumb(index: number): Promise<string | null>;
  deletePoorPhotos(chosen: number[]): Promise<OpSummary>;
  installedApps(): Promise<InstalledApp[]>;
  /** Opens the app's own uninstaller without waiting for it. */
  uninstallApp(id: string): Promise<void>;
  /** Takes about a second to measure processor use. */
  performanceLook(): Promise<PerformanceView>;
  setAppSleeping(exe: string, on: boolean): Promise<void>;
  setStartupApp(id: string, on: boolean): Promise<void>;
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
  /** Create a rule from a detected habit. */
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
  /** Selected ZIP files, or (inside a ZIP) selected entries; empty `ids` means all. */
  zipExtract(session: number, ids: number[]): Promise<OpSummary>;
  /** Password for a ZIP file, kept until the app closes. */
  zipPassword(password: string): Promise<void>;
  /** Active archive/extract job; `total` is 0 when unknown in advance. */
  zipProgress(): Promise<{ done: number; total: number } | null>;
  zipCancel(): Promise<void>;
  /** Permanently delete; prompt the user before calling. */
  fileDestroy(session: number, ids: number[]): Promise<OpSummary>;
  fileDrop(paths: string[], target: DropTarget, effect?: DropEffect): Promise<OpSummary>;
  /** Right mouse button held: prompt on drop for this drag. */
  rightHeld(): Promise<boolean>;
  /** Photos in the Pictures folder, newest first. */
  gallery(): Promise<Photo[]>;
  photoThumb(path: string): Promise<string | null>;
  /** Files being dragged over the window (`over`) or just dropped. Returns an unlisten function. */
  onDrop(handler: (drop: Dropping) => void): Promise<() => void>;
  findPrefix(session: number, prefix: string, from: number): Promise<number | null>;
  /** Total size; `null` if selection includes a folder. */
  sizeOf(session: number, ids: number[]): Promise<number | null>;
  /** Subfolders matching the partial text being typed. */
  suggest(text: string, showHidden: boolean): Promise<Named[]>;
  subfolders(path: string, showHidden: boolean): Promise<Named[]>;
  /** Folder targeted by the shortcut; `null` to open as a file. */
  linkFolder(session: number, id: number): Promise<string | null>;
  /** Total size of all files under a folder; `null` if it cannot be computed. */
  folderSize(session: number, id: number): Promise<number | null>;
  /** Open a terminal window in the session's folder. */
  openTerminal(session: number): Promise<void>;
  /** Close this window. */
  closeWindow(): Promise<void>;
  toggleFullscreen(): Promise<void>;
  minimizeWindow(): Promise<void>;
  /** Maximize the window, or restore if already maximized. */
  toggleMaximize(): Promise<void>;
  isMaximized(): Promise<boolean>;
  /** Each bit represents a present drive letter. */
  driveMask(): Promise<number>;
  /** Move pinned item `path` to the position of `before`. */
  movePin(path: string, before: string): Promise<void>;
  /** `pane`: each pane holds an open folder; 0 is the primary pane. */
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
  /** Names of "Send to" destinations. */
  sendTargets(): Promise<string[]>;
  sendTo(session: number, ids: number[], target: string): Promise<void>;
  showFolderMenu(session: number): Promise<MenuOutcome>;
  driveCommand(path: string, verb: "Eject" | "Format"): Promise<void>;
  driveRename(path: string, label: string): Promise<void>;
  freeSpaceScan(path: string): Promise<FreeSpace>;
  /** Permanently delete the selected categories on drive `path`. */
  freeSpaceClean(path: string, kinds: Junk[], bin: boolean): Promise<Freed>;
  /** Open Windows Disk Cleanup with administrator privileges. */
  freeSpaceSystem(path: string): Promise<void>;
  openItem(session: number, id: number): Promise<void>;
  findIds(session: number, names: string[]): Promise<number[]>;
  /** Item `id`s at positions `start..=end` in the current order. */
  idsIn(session: number, start: number, end: number): Promise<number[]>;
  /** `id`s not hidden by the filter or hidden-file setting. */
  visibleIds(session: number, ids: number[]): Promise<number[]>;
  namesOf(session: number, ids: number[]): Promise<string[]>;
  places(): Promise<Places>;
  extensionProblems(): Promise<ThemeList["problems"]>;
  startDrag(session: number, ids: number[]): Promise<"dropped" | "cancelled">;
  closeDir(session: number): Promise<void>;
  /** Search `path` and all subfolders. The returned session works with `rows`, `openItem`, etc. */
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
  /** Events may arrive before this promise resolves. */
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
  /** Largest first. */
  spaceTypes(session: number, id: number): Promise<ExtTotal[]>;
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
  homeThumb: (path, size, iconOnly) => invoke("home_thumb", { path, size, iconOnly }),
  forgetRecent: (path) => invoke("forget_recent", { path }),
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
  installUpdate: (closePages) => invoke("install_update", { closePages }),
  cancelUpdate: () => invoke("cancel_update"),
  openHomePage: () => invoke("open_home_page"),
  webShow: (site, area) => invoke("web_show", { site, area }),
  webHide: (site) => invoke("web_hide", { site }),
  webClose: (site) => invoke("web_close", { site }),
  webReload: (site) => invoke("web_reload", { site }),
  itemProps: (session, id) => invoke("item_props", { session, id }),
  setItemProps: (session, id, props) => invoke("set_item_props", { session, id, props }),
  officeText: (session, id) => invoke("office_text", { session, id }),
  findWindows: (query, path) => invoke("find_windows", { query, path }),
  cleanupSuggest: (session) => invoke("cleanup_suggest", { session }),
  cleanupApply: (session, names) => invoke("cleanup_apply", { session, names }),
  suggestNames: (session, ids) => invoke("suggest_names", { session, ids }),
  findSimilar: (path) => invoke("find_similar", { path }),
  findPoorPhotos: (path) => invoke("find_poor_photos", { path }),
  poorPhotoThumb: (index) => invoke("poor_photo_thumb", { index }),
  deletePoorPhotos: (chosen) => invoke("delete_poor_photos", { chosen }),
  installedApps: () => invoke("installed_apps"),
  uninstallApp: (id) => invoke("uninstall_app", { id }),
  performanceLook: () => invoke("performance_look"),
  setAppSleeping: (exe, on) => invoke("set_app_sleeping", { exe, on }),
  setStartupApp: (id, on) => invoke("set_startup_app", { id, on }),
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
  comparer: () => invoke("comparer"),
  comparePair: (left, right) => invoke("compare_pair", { left, right }),
  compareFolders: (left, right, content) => invoke("compare_folders", { left, right, content }),
  compareStop: () => invoke("compare_stop"),
  readCompared: (root, rel, offset, len) => invoke("read_compared", { root, rel, offset, len }),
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
    // Paths are only present on enter and drop; reuse the enter paths during drag-over.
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
  spaceTypes: (session, id) => invoke("space_types", { session, id }),
  spaceClose: () => invoke("space_close"),
};
