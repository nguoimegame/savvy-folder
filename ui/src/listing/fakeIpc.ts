import type { ExtTotal, InstalledApp, PerformanceView, PoorPhotosFound, AiView, CleanupItem, GitStatus, Growth, Habit, NameSuggestion, SimilarFound, VersionsFound, DiffLine, QueueState, RoundupItem, SortRule, UserCommand, ComparedItem, Comparison, DuplicateFound, FreeSpace, Freed, Ipc, Junk, LoadedMenu, MenuOutcome, OpSummary, ListEvent, Manifest, Page, HomeFiles, Named, NewVersion, Places, Row, SearchEvent, SearchOpened, SearchStatus, SearchView, SfeError, SpaceEvent, SpaceOpened, SpaceRow, ThemeList, TileMap, TileRequest, View, WebArea, WebSite } from "../ipc";

const folder: SpaceRow = { id: 0, name: "x", ext: "", kind: "folder", size: 0, files: 0, modifiedMs: 0, unreadable: false };

export const view = (over: Partial<View> = {}): View => ({ key: "name", desc: false, filter: "", showHidden: false, ...over });

export const searchView = (over: Partial<SearchView> = {}): SearchView => ({ query: "", key: "name", desc: false, showHidden: false, ...over });

/** Fake search session IDs start from here. */
const SEARCHES = 1000;

/** Fake IPC: holds the list in memory and can defer rows() responses to test late pages. */
export function fakeIpc(names: string[], opts: { fail?: SfeError; folders?: string[] } = {}) {
  const files: Row[] = names.map((name, id) => ({ id, name, ext: opts.folders?.includes(name) ? "" : name.split(".").pop()!, kind: opts.folders?.includes(name) ? "folder" : "file", size: 10, modifiedMs: 0, cloudOnly: false }));
  let order = files;
  let version = 1;
  let held: Array<() => void> = [];
  // Search results have their own list and version.
  let found: Row[] = [];
  let foundVersion = 0;
  const seek = (query: string) => {
    found = query ? files.filter((f) => f.name.includes(query)).map((f) => ({ ...f, folder: "Con" })) : [];
    return ++foundVersion;
  };
  const summary = async (): Promise<OpSummary> => ({ message: "", names: [], undoable: false });
  const ipc = {
    fileDelete: (_session: number, _ids: number[]) => summary(),
    fileClipboard: async (_session: number, _ids: number[], _cut: boolean) => {},
    fileRename: (_session: number, _id: number, _name: string) => summary(),
    fileNew: (_session: number, _folder: boolean) => summary(),
    filePaste: (_session: number) => summary(),
    filePasteInto: (_session: number, _id: number) => summary(),
    fileUndo: () => summary(),
    spaceDelete: (_session: number, _id: number) => summary(),
    spaceClipboard: async (_session: number, _id: number, _cut: boolean) => {},
    holdRows: false,
    opened: 0,
    releaseRows() {
      const now = held.reverse();
      held = [];
      now.forEach((resolve) => resolve());
    },
    initialPath: async () => ({ path: "C:\\x", explicit: false }),
    missingDirs: async (_paths: string[]): Promise<string[]> => [],
    newWindow: async (_path: string) => {},
    pin: async (_path: string) => {},
    unpin: async (_path: string) => {},
    resolveAddress: async (text: string) => text,
    home: async (): Promise<HomeFiles> => ({ favorites: [], recent: [] }),
    homeThumb: async (_path: string, _size: number, _iconOnly: boolean): Promise<string | null> => null,
    forgetRecent: async (_path: string) => {},
    favorite: async (_path: string) => {},
    unfavorite: async (_path: string) => {},
    openPath: async (_path: string) => {},
    thumbnail: async (_session: number, _id: number, _size: number, _iconOnly: boolean): Promise<string | null> => null,
    itemDetails: async (_session: number, _id: number): Promise<{ dimensions: string; author: string } | null> => null,
    fileRedo: (_session: number) => summary(),
    fileRenameMany: (_session: number, _ids: number[], _first: number, _name: string) => summary(),
    newTypes: async (): Promise<{ ext: string; label: string }[]> => [],
    fileNewFrom: (_session: number, _ext: string, _label: string) => summary(),
    newShortcut: async (_session: number) => {},
    filePasteAt: (_path: string) => summary(),
    spaceRename: (_session: number, _id: number, _name: string) => summary(),
    shareItems: async (_session: number, _ids: number[]) => {},
    openWith: async (_session: number, _id: number) => {},
    sendTargets: async (): Promise<string[]> => [],
    sendTo: async (_session: number, _ids: number[], _target: string) => {},
    showFolderMenu: async (_session: number): Promise<"invoked" | "cancelled"> => "cancelled",
    driveCommand: async (_path: string, _verb: "Eject" | "Format") => {},
    driveRename: async (_path: string, _label: string) => {},
    freeSpaceScan: async (_path: string): Promise<FreeSpace> => ({ junk: [], bin: 0, system: false }),
    freeSpaceClean: async (_path: string, _kinds: Junk[], _bin: boolean): Promise<Freed> => ({ bytes: 0, left: 0, binError: null }),
    freeSpaceSystem: async (_path: string) => {},
    zipCompress: (_session: number, _ids: number[]) => summary(),
    zipExtract: (_session: number, _ids: number[]) => summary(),
    zipPassword: async (_password: string) => {},
    zipProgress: async (): Promise<{ done: number; total: number } | null> => null,
    zipCancel: async () => {},
    binList: async (): Promise<{ id: string; name: string; from: string; deletedMs: number; size: number; folder: boolean }[]> => [],
    binRestore: (_ids: string[]) => summary(),
    binEmpty: async () => {},
    devices: async (): Promise<{ name: string; parsing: string; folder: boolean }[]> => [],
    shellList: async (_place: string): Promise<{ name: string; parsing: string; folder: boolean }[]> => [],
    shellOpen: async (_parsing: string) => {},
    shellCopyToDownloads: async (_items: string[]) => "C:\\Users\\x\\Downloads",
    shellPaste: async (_place: string) => "Đã gửi 1 file lên máy chủ",
    mapDrive: async (_connect: boolean) => {},
    // Already default so the prompt does not interfere with other tests.
    isDefaultExplorer: async () => true,
    setDefaultExplorer: async (_on: boolean) => {},
    newerVersion: async (): Promise<NewVersion | null> => null,
    installUpdate: async (_closePages: boolean) => {},
    cancelUpdate: async () => {},
    openHomePage: async () => {},
    webShow: async (_site: WebSite, _area: WebArea) => {},
    webHide: async (_site: WebSite) => {},
    webClose: async (_site: WebSite) => {},
    webReload: async (_site: WebSite) => {},
    itemProps: async (_session: number, _id: number): Promise<{ title: string; tags: string; stars: number; comment: string } | null> => null,
    setItemProps: async (_session: number, _id: number, _props: { title: string; tags: string; stars: number; comment: string }) => {},
    officeText: async (_session: number, _id: number) => "",
    findWindows: async (_query: string, _path: string | null) => ({
      files: [] as { name: string; folder: string; size: number; modifiedMs: number; isFolder: boolean }[],
      complete: true,
    }),
    cutIds: async (_session: number): Promise<number[]> => [],
    fileDestroy: (_session: number, _ids: number[]) => summary(),
    fileDrop: (_paths: string[], _target: { session?: number; id?: number; path?: string }, _effect?: "copy" | "move" | "link") => summary(),
    rightHeld: async () => false,
    gallery: async (): Promise<{ name: string; folder: string; modifiedMs: number }[]> => [],
    photoThumb: async (_path: string): Promise<string | null> => null,
    onDrop: async (_handler: (drop: import("../ipc").Dropping) => void) => () => {},
    findPrefix: async (_session: number, prefix: string, from: number): Promise<number | null> => {
      const n = order.length;
      for (let step = 0; step < n; step++) if (order[(from + step) % n].name.toLowerCase().startsWith(prefix.toLowerCase())) return (from + step) % n;
      return null;
    },
    sizeOf: async (_session: number, ids: number[]): Promise<number | null> =>
      ids.some((id) => files[id].kind === "folder") ? null : ids.reduce((sum, id) => sum + (files[id].size ?? 0), 0),
    suggest: async (_text: string, _showHidden: boolean): Promise<Named[]> => [],
    subfolders: async (_path: string, _showHidden: boolean): Promise<Named[]> => [],
    linkFolder: async (_session: number, _id: number): Promise<string | null> => null,
    folderSize: async (_session: number, _id: number): Promise<number | null> => null,
    renameItems: async (_session: number, _ids: number[]) => [] as { id: number; name: string; folder: boolean; modifiedMs: number }[],
    fileRenameList: async (_session: number, _ids: number[], _names: string[]) => ({ message: "", names: [] as string[], undoable: true }),
    cleanupSuggest: async (_session: number): Promise<CleanupItem[]> => [],
    cleanupApply: async (_session: number, _names: string[]) => ({ message: "", names: [], undoable: false }),
    suggestNames: async (_session: number, _ids: number[]): Promise<NameSuggestion[]> => [],
    findSimilar: async (_path: string): Promise<SimilarFound> => ({ groups: [], complete: true }),
    findPoorPhotos: async (_path: string): Promise<PoorPhotosFound> => ({ photos: [], complete: true }),
    poorPhotoThumb: async (_index: number): Promise<string | null> => null,
    deletePoorPhotos: (_chosen: number[]) => summary(),
    installedApps: async (): Promise<InstalledApp[]> => [],
    uninstallApp: async (_id: string) => {},
    performanceLook: async (): Promise<PerformanceView> => ({ apps: [], startup: [] }),
    setAppSleeping: async (_exe: string, _on: boolean) => {},
    setStartupApp: async (_id: string, _on: boolean) => {},
    similarThumb: async (_group: number, _index: number): Promise<string | null> => null,
    moveTargets: async (_session: number, _ids: number[]): Promise<string[]> => [],
    moveTo: async (_session: number, _ids: number[], _dest: string): Promise<OpSummary> => ({ message: "Đã chuyển 1 mục", names: [], undoable: true }),
    findVersions: async (_path: string): Promise<VersionsFound> => ({ groups: [] }),
    diffVersions: async (_group: number, _older: number, _newer: number): Promise<{ lines: DiffLine[]; cut: boolean; identical: boolean }> => ({ lines: [], cut: false, identical: false }),
    fileSource: async (_session: number, _id: number): Promise<{ url: string; site: string } | null> => null,
    sameSource: async (_session: number, _id: number): Promise<{ name: string; folder: string }[]> => [],
    sortRules: async (): Promise<SortRule[]> => [],
    setSortRules: async (_rules: SortRule[]) => {},
    rulesPreview: async (_session: number): Promise<CleanupItem[]> => [],
    roundupLook: async (_session: number): Promise<RoundupItem[]> => [],
    roundupApply: async (_session: number, _names: string[]) => ({ message: "", names: [], undoable: false }),
    ruleHabits: async (_session: number): Promise<Habit[]> => [],
    acceptHabit: async (_session: number, _exts: string[], _dest: string, _name: string, _nameHas: string) => {},
    declineHabit: async (_session: number, _exts: string[], _dest: string) => {},
    rulesApply: async (_session: number, _names: string[]) => ({ message: "", names: [], undoable: false }),
    extensionCommands: async (): Promise<UserCommand[]> => [],
    userCommands: async (): Promise<UserCommand[]> => [],
    setUserCommands: async (_commands: UserCommand[]) => {},
    runUserCommand: async (_session: number, _ids: number[], _name: string) => {},
    queueState: async (): Promise<QueueState | null> => null,
    queueControl: async (_paused: boolean | null, _cancel: boolean) => {},
    queuePaste: async (_session: number) => "",
    gitStatus: async (_path: string): Promise<GitStatus | null> => null,
    convertImages: async (_session: number, _ids: number[], _format: string, _maxSide: number) => "",
    labels: async (): Promise<Record<string, string>> => ({}),
    setLabels: async (_session: number, _ids: number[], _color: string | null) => {},
    labelled: async (_path: string, _color: string | null) => ({ files: [], complete: true }),
    fileHashes: async (_session: number, _id: number) => ({ md5: "", sha256: "" }),
    findDuplicates: async (_path: string): Promise<DuplicateFound> => ({ groups: [], complete: true }),
    deleteDuplicates: async (_chosen: [number, number][]) => ({ message: "", names: [], undoable: false }),
    comparer: async (): Promise<Manifest | null> => null,
    comparePair: async (_left: string, _right: string): Promise<[ComparedItem, ComparedItem]> => [{ name: "a", isFolder: true, size: 0 }, { name: "b", isFolder: true, size: 0 }],
    compareFolders: async (_left: string, _right: string, _content: boolean): Promise<Comparison> => ({ diffs: [], complete: true }),
    compareStop: async () => {},
    readCompared: async (_root: string, _rel: string, _offset: number, len: number) => new ArrayBuffer(len),
    syncFolders: async (_from: string, _to: string, _rels: string[]) => ({ message: "", names: [], undoable: false }),
    findInImages: async (_query: string, _path: string) => ({ files: [], complete: true }),
    indexSettings: async () => ({ enabled: false, roots: [] as string[], progress: { images: 0, imagesTotal: 0, documents: 0, documentsTotal: 0 } }),
    setIndexSettings: async (enabled: boolean, roots: string[]) => ({ enabled, roots, progress: { images: 0, imagesTotal: 0, documents: 0, documentsTotal: 0 } }),
    meaningSearch: async (_query: string, _path: string) => ({ files: [], complete: true }),
    summarize: async (_session: number, _id: number) => ({ lines: [] as string[], byModel: false }),
    related: async (_session: number, _id: number) => [],
    modelSettings: async () => ({ enabled: false, port: 1234, embed: "", chat: "" }),
    setModelSettings: async (_settings: unknown) => {},
    openTerminal: async (_session: number) => {},
    closeWindow: async () => {},
    toggleFullscreen: async () => {},
    minimizeWindow: async () => {},
    toggleMaximize: async () => {},
    isMaximized: async () => false,
    driveMask: async () => 4,
    movePin: async (_path: string, _before: string) => {},
    async openDir(_path: string, _view: View, onEvent: (e: ListEvent) => void) {
      ipc.opened++;
      queueMicrotask(() => onEvent(opts.fail ? { type: "failed", error: opts.fail } : { type: "done", version, total: order.length }));
      return ipc.opened;
    },
    /** Recorded `searchOpen` calls. */
    searches: [] as { path: string; force: boolean; query: string }[],
    /** Partial `SearchOpened` overrides for the next open. */
    reopen: {} as Partial<SearchOpened>,
    searchEvent: (_e: SearchEvent) => {},
    /** Emit status for the latest search session. */
    searchStatus(over: Partial<SearchStatus> = {}) {
      const status = { version: foundVersion, total: found.length, hidden: 0, read: files.length, unreadable: 0, phase: "done" as const, stale: false, finishedMs: 0 };
      ipc.searchEvent({ type: "status", ...status, ...over });
    },
    async searchOpen(path: string, force: boolean, next: SearchView, onEvent: (e: SearchEvent) => void): Promise<SearchOpened> {
      ipc.searches.push({ path, force, query: next.query });
      seek(next.query);
      ipc.searchEvent = onEvent;
      queueMicrotask(() => ipc.searchStatus());
      return { session: SEARCHES + ipc.searches.length, tree: ipc.searches.length, gap: false, error: null, ...ipc.reopen };
    },
    async searchSetView(_session: number, next: SearchView) {
      const now = seek(next.query);
      queueMicrotask(() => ipc.searchStatus());
      return now;
    },
    searchStop: async (_session: number) => {},
    rows(session: number, start: number, len: number): Promise<Page> {
      const searching = session >= SEARCHES;
      const list = searching ? found : order;
      const page = { version: searching ? foundVersion : version, total: list.length, rows: list.slice(start, start + len) };
      if (!ipc.holdRows) return Promise.resolve(page);
      return new Promise((resolve) => held.push(() => resolve(page)));
    },
    async setView(_session: number, next: View) {
      const found = files.filter((f) => f.name.includes(next.filter));
      order = next.desc ? found.reverse() : found;
      return ++version;
    },
    rowPath: async (_session: number, id: number) => `C:\\x\\${files[id].name}`,
    showContextMenu: async () => "cancelled" as MenuOutcome,
    menuLoad: async (_session: number, _ids: number[]): Promise<LoadedMenu> => ({ token: 1, items: [] }),
    menuRun: async (_session: number, _ids: number[], _token: number, _item: number) => "invoked" as MenuOutcome,
    menuRelease: async (_token: number) => {},
    fileProperties: async (_session: number, _ids: number[]) => {},
    startDrag: async () => "cancelled" as const,
    openItem: async (_session: number, _id: number) => {},
    findIds: async (_session: number, _names: string[]): Promise<number[]> => [],
    idsIn: async (session: number, start: number, end: number) => (session >= SEARCHES ? found : order).slice(start, end + 1).map((f) => f.id),
    visibleIds: async (session: number, ids: number[]) => ids.filter((id) => (session >= SEARCHES ? found : order).some((f) => f.id === id)),
    namesOf: async (_session: number, ids: number[]) => ids.map((id) => files[id].name),
    places: async (): Promise<Places> => ({ folders: [], pinned: [], drives: [], wsl: [] }),
    extensionProblems: async (): Promise<ThemeList["problems"]> => [],
    closeDir: async (_session: number) => {},
    themes: async (): Promise<ThemeList> => ({ selected: "system", themes: [], problems: [] }),
    setTheme: async (_id: string) => {},
    ai: { enabled: false, roots: [], mcpCommand: "C:\\app\\sfe.exe" } as AiView,
    aiSettings: async (): Promise<AiView> => ({ ...ipc.ai }),
    setAiEnabled: async (enabled: boolean): Promise<AiView> => (ipc.ai = { ...ipc.ai, enabled }),
    addAiRoot: async (path: string): Promise<AiView> => (ipc.ai = { ...ipc.ai, roots: [...ipc.ai.roots, path] }),
    removeAiRoot: async (path: string): Promise<AiView> => (ipc.ai = { ...ipc.ai, roots: ipc.ai.roots.filter((r) => r !== path) }),
    viewerFor: async (_ext: string): Promise<Manifest | null> => null,
    readRange: async (_session: number, _id: number, _offset: number, len: number) => new ArrayBuffer(len),
    spaceOpen: async (_path: string, _force: boolean, _onEvent: (e: SpaceEvent) => void): Promise<SpaceOpened> => ({ session: 1, focus: 0, scannedMs: null, gap: false }),
    spaceTiles: async (_session: number, _request: TileRequest): Promise<TileMap> => ({ version: 1, focus: folder, tiles: [] }),
    spaceRow: async (_session: number, id: number): Promise<SpaceRow> => ({ ...folder, id }),
    spacePath: async (_session: number, id: number) => `C:\\x\\${id}`,
    spaceMenu: async (_session: number, _id: number) => "cancelled" as MenuOutcome,
    spaceMenuLoad: async (_session: number, _id: number): Promise<LoadedMenu> => ({ token: 1, items: [] }),
    spaceMenuRun: async (_session: number, _id: number, _token: number, _item: number) => "invoked" as MenuOutcome,
    spaceProperties: async (_session: number, _id: number) => {},
    spaceOpenItem: async (_session: number, _id: number) => {},
    spaceStop: async (_session: number) => {},
    spaceTypes: async (_session: number, _id: number): Promise<ExtTotal[]> => [],
    spaceGrowth: async (_session: number): Promise<Growth | null> => null,
    spaceClose: async () => {},
  };
  return ipc satisfies Ipc;
}
