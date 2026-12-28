import { useCallback, useEffect, useRef, useState } from "react";
import "./app.css";
import { Art } from "./decor/Art";
import { Backdrop } from "./decor/Backdrop";
import { play, ripple } from "./decor/motion";
import { Details } from "./details/Details";
import type { DropTarget, Ipc, MenuOutcome, Row, SfeError, SortKey, SpaceRow, Theme, View, NewType, GitStatus, UserCommand } from "./ipc";
import { FileTable } from "./listing/FileTable";
import { formatSize } from "./listing/format";
import { hasColumns, type Layout, LAYOUTS } from "./listing/layouts";
import { type ListingApi, useListing } from "./listing/useListing";
import { Home } from "./home/Home";
import { BIN, crumbs, GALLERY, HOME, NET, parentOf, samePath } from "./nav/path";
import { Gallery } from "./nav/Gallery";
import { ShellBrowser } from "./nav/ShellBrowser";
import { RecycleBin } from "./nav/RecycleBin";
import { remember as rememberTyped } from "./nav/typed";
import { Sidebar } from "./nav/Sidebar";
import { type Mode, TopBar } from "./nav/TopBar";
import { ItemMenu } from "./menu/ItemMenu";
import { type Command, type Entry, Menu, type Point } from "./menu/Menu";
import { Palette } from "./menu/Palette";
import { QuickLook } from "./details/QuickLook";
import { CleanupDialog } from "./ops/CleanupDialog";
import { CompareDialog } from "./ops/CompareDialog";
import { DuplicatesDialog } from "./ops/DuplicatesDialog";
import { LABELS, labelKey } from "./ops/labels";
import { loadShelf, saveShelf, Shelf } from "./ops/Shelf";
import { RenameDialog } from "./ops/RenameDialog";
import { IMAGES, ImagesDialog } from "./ops/ImagesDialog";
import { QueueStatus } from "./ops/QueueStatus";
import { ACTIONS, translate } from "./nav/hotkeys";
import { Column } from "./listing/Column";
import type { RenameItem } from "./ops/renamePlan";
import { type SideHandle, SidePane } from "./listing/SidePane";
import { BlankMenu } from "./ops/BlankMenu";
import { CommandBar } from "./ops/CommandBar";
import { ConfirmDialog, PromptDialog } from "./ops/ConfirmDialog";
import { useDrop } from "./ops/useDrop";
import { ZipProgress } from "./ops/ZipProgress";
import { useFileOps } from "./ops/useFileOps";
import { DeepSearch, type Deep } from "./search/DeepSearch";
import { loadSearches, remembered, toggled } from "./search/saved";
import { Understood } from "./search/Understood";
import { SearchHints } from "./search/SearchHints";
import { SearchStatus } from "./search/SearchStatus";
import { useSearch } from "./search/useSearch";
import { DEFAULT_VIEW, type FolderView, folderView, rememberView } from "./settings/folderViews";
import { loadPrefs, type Prefs, savePrefs } from "./settings/prefs";
import { DefaultPrompt } from "./settings/DefaultPrompt";
import { SettingsPanel } from "./settings/SettingsPanel";
import { useDefaultExplorer } from "./settings/useDefaultExplorer";
import { SpaceMap } from "./space/SpaceMap";
import { TabStrip } from "./tabs/TabStrip";
import { type Saved, save } from "./tabs/saved";
import { type Kept, type Tab, useTabs } from "./tabs/useTabs";

/** Việc cần làm lại khi thư mục `path` đọc xong ở một lần mở mới. */
interface Restore {
  path: string;
  session?: number;
  names: string[];
  /** Vị trí cuộn cần giữ; không có thì cuộn tới mục được chọn. */
  top?: number;
  /** Vào đổi tên mục đầu tiên, sau khi tạo mới. */
  edit?: boolean;
}

/** Mở nhiều hơn thế này một lúc thường là bấm nhầm. */
const OPEN_AT_ONCE = 15;

/** Các kiểu xem từ nhỏ tới lớn. */
const ZOOM_STEPS: Layout[] = ["content", "tiles", "compact", "details", "list", "medium", "large", "xlarge"];
const WHEEL_NOTCH = 100;

/** Tên các kiểu xem, để bảng lệnh ghi rõ chúng là kiểu xem. */
const LAYOUTS_NAMES = new Set<string>(Object.values(LAYOUTS).map((l) => l.label));

/** Đuôi file nén giải được: ZIP do app đọc, còn lại nhờ `tar.exe` của Windows. */
const ARCHIVES = ["zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "xz", "zst"];

/** Phiên đóng trong lúc hỏi thì câu trả lời không còn cần nữa. */
const ignore = () => {};

/** Chỗ đang đứng trong Danh sách. */
interface Left {
  session?: number;
  ids: number[];
  top: number;
}

export function App({ ipc, initialPath, saved, keepTabs }: { ipc: Ipc; initialPath: string; saved?: Saved; keepTabs?: boolean }) {
  const tabs = useTabs(initialPath, saved);
  const { history } = tabs;
  const { path } = history;
  const searching = !!history.search;
  const query = history.search?.query ?? "";
  const [searches, setSearches] = useState(loadSearches);
  const [deep, setDeep] = useState<Deep>();
  // Gõ câu khác hay rời tìm kiếm thì bỏ kết quả của Windows.
  const keepDeep = useRef(false);
  useEffect(() => {
    if (keepDeep.current) keepDeep.current = false;
    else setDeep(undefined);
  }, [query, searching]);
  /** Kết quả của Windows đang che bảng: không được còn gì chọn ở phía sau. */
  const covered = searching && !!deep;
  const searchDeep = (next: Deep) => {
    setDeep(next);
    setSelected(new Set());
  };
  useEffect(() => {
    const text = query.trim();
    if (!text) return;
    // Chỉ nhớ câu đã đứng yên một lúc, không nhớ từng chữ đang gõ.
    const wait = setTimeout(() => setSearches((all) => remembered(all, text)), 1500);
    return () => clearTimeout(wait);
  }, [query]);
  const [view, setView] = useState<View>(() => {
    const { key, desc, filter, showHidden, group } = tabs.kept;
    const saved = folderView(path);
    return { key: saved?.key ?? key, desc: saved?.desc ?? desc, filter, showHidden, group: saved ? saved.group : group };
  });
  const [selected, setSelected] = useState(new Set<number>());
  const [prefs, setPrefs] = useState(loadPrefs);
  const changePrefs = (next: Prefs) => (setPrefs(next), savePrefs(next));
  const [reveal, setReveal] = useState<{ at: number; version: number }>();
  const scroller = useRef<HTMLDivElement>(null);
  // Danh sách vẫn mở trong lúc tìm, để đóng tìm kiếm là thấy ngay.
  // Home, Mạng và Thùng rác là trang ảo: không có danh sách, thanh lệnh hay cột chi tiết.
  const atHome = path.startsWith("sfe:");
  const listing = useListing(ipc, atHome ? undefined : path, { ...view, showSystem: prefs.showSystem });
  const found = useSearch(ipc, searching ? path : undefined, { query, key: view.key, desc: view.desc, showHidden: view.showHidden });
  const rows: ListingApi = searching ? found : listing;

  /** Lần mở, mục đang chọn và vị trí cuộn của Danh sách lúc sang Bản đồ hay tìm kiếm. */
  const left = useRef<Left>({ ids: [], top: 0 });
  /** Chỗ của Danh sách cần trả lại khi đóng tìm kiếm mà không phải đọc lại. */
  const stay = useRef<Left>(undefined);

  // id chỉ có nghĩa trong một lần mở.
  useEffect(() => {
    const kept = stay.current?.session === rows.session ? stay.current : undefined;
    stay.current = undefined;
    setSelected(new Set(kept?.ids));
    setReveal(undefined);
    setEditing(undefined);
    deferred.current = undefined; // phiên mới đã đọc lại rồi
    if (kept && scroller.current) scroller.current.scrollTop = kept.top;
  }, [rows.session]);

  /** Lần đọc lại phải đợi vì người dùng đang gõ tên: đọc lại ngay sẽ làm mất ô đổi tên. */
  const deferred = useRef<() => void>(undefined);
  /** `id` của mục đang đổi tên tại chỗ. */
  const [editing, setEditing] = useState<number>();
  const [blankMenu, setBlankMenu] = useState<Point>();
  /** Menu của các mục `ids`; chỉ đúng khi bảng còn ở phiên `session`. */
  const [itemMenu, setItemMenu] = useState<{ session: number; ids: number[]; at: Point }>();
  const closeBlankMenu = useCallback(() => setBlankMenu(undefined), []);
  const [theme, setTheme] = useState<Theme>();
  const [settingsOpen, setSettingsOpen] = useState(false);
  const explorer = useDefaultExplorer(ipc);
  const [editRequest, setEditRequest] = useState(0);
  const [filterRequest, setFilterRequest] = useState(0);
  const [searchRequest, setSearchRequest] = useState(0);
  // Nhớ dòng đang xem để khung xem không chớp khi danh sách được sắp xếp lại.
  // Tổng dung lượng các mục đang chọn; có thư mục thì không biết.
  const [chosenSize, setChosenSize] = useState<number | null>(null);
  useEffect(() => {
    const session = rows.session;
    setChosenSize(null);
    if (searching || session === undefined || !selected.size) return;
    let stale = false;
    ipc.sizeOf(session, [...selected]).then(
      (size) => !stale && setChosenSize(size),
      () => {},
    );
    return () => void (stale = true);
  }, [ipc, selected, rows.session, rows.version, searching]);
  const picked = useRef<{ session: number; row: Row }>(undefined);
  const only = selected.size === 1 ? [...selected][0] : undefined;
  const seen = only === undefined ? undefined : rows.find(only);
  if (seen && rows.session !== undefined) picked.current = { session: rows.session, row: seen };
  const viewed = picked.current?.row.id === only && picked.current?.session === rows.session ? picked.current : undefined;

  const [problem, setProblem] = useState("");
  const [homeReload, setHomeReload] = useState(0);

  // Chỉ Bản đồ mới quét, nên app luôn mở ở Danh sách và không nhớ kiểu xem.
  const [mode, setMode] = useState<Mode>("list");
  const [layout, setLayout] = useState<Layout>(() => folderView(path)?.layout ?? tabs.kept.layout);
  // Sang thư mục khác trong cùng tab thì dùng kiểu xem thư mục đó đã nhớ; đổi tab thì `switchTo` lo.
  const [shownAt, setShownAt] = useState({ tab: tabs.active, path });
  if (shownAt.tab !== tabs.active || shownAt.path !== path) {
    setShownAt({ tab: tabs.active, path });
    if (shownAt.tab === tabs.active) {
      const to = folderView(path) ?? DEFAULT_VIEW;
      setLayout(to.layout);
      setView((v) => ({ ...v, key: to.key, desc: to.desc, group: to.group }));
    }
  }
  /** Người dùng đổi cách xem: áp dụng và nhớ cho thư mục này. */
  const choose = (change: Partial<FolderView>) => {
    const next: FolderView = { layout, key: view.key, desc: view.desc, group: view.group, ...change };
    setLayout(next.layout);
    setView((v) => ({ ...v, key: next.key, desc: next.desc, group: next.group }));
    if (!history.search) rememberView(path, next);
  };
  // Tìm kiếm phủ lên kiểu xem đang dùng: Bản đồ phải đóng, để hai màn không cùng giữ một cây.
  const onMap = mode === "map" && !searching && !atHome;
  // Mỗi kiểu xem một bộ lọc: cú pháp của Bản đồ không phải lọc theo tên.
  const [mapFilter, setMapFilter] = useState("");
  const [spaceRow, setSpaceRow] = useState<SpaceRow>();
  /** Phiên của Bản đồ cho ô đang chọn; không có khi ô đó không nhận lệnh. */
  const [spaceSession, setSpaceSession] = useState<number>();
  const [mapReload, setMapReload] = useState(0);
  const [mapFocus, setMapFocus] = useState(0);
  const current = useRef(rows.session);
  current.current = rows.session;
  const listed = useRef(listing.session);
  listed.current = listing.session;
  const restore = useRef<Restore>(undefined);
  /** Phiên của Danh sách mà một lệnh trong menu của kết quả tìm kiếm có thể đã làm cũ. */
  const outdated = useRef<number>(undefined);

  /** Rời thư mục đang xem: ô lọc chỉ có nghĩa cho thư mục đó. */
  const leave = () => {
    setProblem("");
    setSearchRequest(0); // Quay lại tìm kiếm thì con trỏ không nhảy vào ô tìm
    if (searching) history.update({ query, top: scroller.current?.scrollTop, id: only, tree: found.opened?.tree });
    // Danh sách chưa kịp trả chỗ cũ mà đã đổi thư mục trên Bản đồ: chỗ cũ không còn nghĩa.
    if (onMap) restore.current = undefined;
    setView((v) => (v.filter ? { ...v, filter: "" } : v));
    setMapFilter("");
    setSpaceRow(undefined);
  };
  /** Đọc lại thư mục đang xem mà vẫn chọn các mục `ids` và cuộn ở `top`. */
  const reread = (ids: number[], top: number) => {
    const session = listing.session;
    const again = () => listing.reload();
    if (session === undefined) return again();
    const kept = (names: string[]) => {
      if (listed.current !== session) return;
      restore.current = { path, session, top, names };
      again();
    };
    if (!ids.length) return kept([]);
    void ipc.namesOf(session, ids).then(kept, () => kept([]));
  };
  const reload = () => {
    setProblem("");
    if (searching) return found.reload();
    if (atHome) return setHomeReload((n) => n + 1);
    if (onMap) return setMapReload((n) => n + 1);
    reread([...selected], scroller.current?.scrollTop ?? 0);
  };
  // Bảng bị gỡ khi sang chỗ khác, nên phải nhớ chỗ đang đứng từ trước.
  const remember = () => {
    left.current = { session: listing.session, ids: [...selected], top: scroller.current?.scrollTop ?? 0 };
  };
  const search = () => {
    if (atHome) return;
    setProblem("");
    setSearchRequest((n) => n + 1);
    if (searching) return;
    if (!onMap) remember();
    setSpaceRow(undefined);
    history.update({ query: "" });
  };
  const show = (next: Mode) => {
    if (next === "map") setMapFocus((n) => n + 1);
    if (next === mode && !searching) return;
    if (next === "map" && !searching) remember();
    setMode(next);
    setProblem("");
    setSpaceRow(undefined);
    if (searching) history.update(undefined);
    if (next === "map") return;
    const session = listing.session;
    // Menu của Windows trên Bản đồ hay kết quả tìm kiếm có thể đã xóa, đổi tên file, nên về là đọc lại.
    const changed = mode === "map" || (outdated.current !== undefined && outdated.current === session);
    outdated.current = undefined;
    const pending = restore.current;
    if (pending?.path === path) {
      // Lần đọc lại trước chưa kịp trả chỗ cũ: để lần này trả.
      pending.session = session;
      listing.reload();
    } else if (session === left.current.session) {
      if (changed) reread(left.current.ids, left.current.top);
      else stay.current = left.current;
    } else if (changed) listing.reload();
  };
  const closeSearch = () => show(mode);
  const go = (next: string) => {
    if (samePath(next, path)) return searching ? closeSearch() : reload();
    leave();
    history.push(next);
  };
  const up = () => {
    const parent = parentOf(path);
    if (!parent) return;
    if (!onMap) restore.current = { path: parent, names: [crumbs(path).at(-1)!.label] };
    leave();
    history.push(parent);
  };
  const back = () => {
    if (!history.canBack) return;
    leave();
    history.back();
  };
  const forward = () => {
    if (!history.canForward) return;
    leave();
    history.forward();
  };

  /** Đi tới chữ gõ ở thanh địa chỉ. */
  const goTyped = (text: string) => {
    setProblem("");
    if (text.toLowerCase() === "home") return go(HOME);
    const arrive = (path: string) => {
      latestGo.current(path);
      // Chỗ không có thì không đáng nhớ.
      void ipc.missingDirs([path]).then((missing) => missing.length || rememberTyped(text), ignore);
    };
    // Đường dẫn thường thì đi ngay, khỏi hỏi Windows.
    if (!text.includes("%") && !/^shell:/i.test(text)) return arrive(text);
    const tab = tabs.active;
    ipc.resolveAddress(text).then((path) => activeTab.current === tab && arrive(path), failed);
  };
  // Câu trả lời về sau một lần vẽ khác, nên phải đọc tab và `go` mới nhất.
  const latestGo = useRef(go);
  latestGo.current = go;
  const activeTab = useRef(tabs.active);
  activeTab.current = tabs.active;

  const jumpTo = (by: number) => {
    leave();
    history.jump(by);
  };

  // Nút bên hông chuột.
  const sideButton = (e: MouseEvent) => {
    if (e.button !== 3 && e.button !== 4) return;
    e.preventDefault();
    if (e.type === "mouseup" && !settingsOpen && !document.querySelector(".confirm")) (e.button === 3 ? back : forward)();
  };
  const latestSide = useRef(sideButton);
  latestSide.current = sideButton;
  useEffect(() => {
    const listen = (e: MouseEvent) => latestSide.current(e);
    window.addEventListener("mousedown", listen);
    window.addEventListener("mouseup", listen);
    return () => {
      window.removeEventListener("mousedown", listen);
      window.removeEventListener("mouseup", listen);
    };
  }, []);

  // Đọc lại sau một lệnh trong menu không được làm người dùng mất chỗ đang đứng.
  useEffect(() => {
    const kept = restore.current;
    const session = listing.session;
    // Ở Bản đồ hay tìm kiếm không có bảng để trả vị trí cuộn; `show` lo việc đó lúc về.
    if (mode !== "list" || searching || !kept || !listing.done || session === undefined || session === kept.session) return;
    restore.current = undefined;
    if (kept.path !== path) return;
    if (scroller.current && kept.top !== undefined) scroller.current.scrollTop = kept.top;
    if (!kept.names.length) return;
    // id đổi sau khi đọc lại, nên chọn lại theo tên.
    const { version } = listing;
    // Mục đang bị ẩn hay bị lọc mất (ví dụ lên cha từ thư mục ẩn) thì không được chọn.
    void ipc.findIds(session, kept.names).then(async (found) => {
      const ids = await ipc.visibleIds(session, found);
      if (current.current !== session) return;
      setSelected(new Set(ids));
      if (kept.edit && ids.length) setEditing(ids[0]);
      if (kept.top !== undefined || !ids.length) return;
      const order = await listing.idsIn(0, Math.max(0, listing.total - 1));
      const at = order.indexOf(ids[0]);
      if (current.current === session && at >= 0) setReveal({ at, version });
    }).catch(ignore);
  }, [listing.done, listing.session]);

  // Quay lại một lần tìm: về chỗ cũ, nếu vẫn là lần đọc đó nên `id` còn đúng.
  const returned = useRef<number>(undefined);
  useEffect(() => {
    const { session, opened, status } = found;
    if (session === undefined || !status || returned.current === session) return;
    returned.current = session;
    const { top, id, tree } = history.search ?? {};
    if (tree === undefined || tree !== opened?.tree) return;
    if (scroller.current && top !== undefined) scroller.current.scrollTop = top;
    if (id === undefined) return;
    void ipc.visibleIds(session, [id]).then((ids) => {
      if (current.current === session) setSelected((now) => (now.size ? now : new Set(ids)));
    }, ignore);
  }, [found.session, found.status]);

  // Bộ lọc hay chế độ ẩn file che mất mục nào thì bỏ chọn mục đó.
  useEffect(() => {
    const session = rows.session;
    if (session === undefined || !selected.size) return;
    const asked = [...selected];
    let stale = false;
    void ipc.visibleIds(session, asked).then((ids) => {
      if (stale || current.current !== session || ids.length === asked.length) return;
      const shown = new Set(ids);
      const hidden = new Set(asked.filter((id) => !shown.has(id)));
      setSelected((now) => new Set([...now].filter((id) => !hidden.has(id))));
    }, ignore);
    return () => void (stale = true);
  }, [rows.version]);

  /** Lần chuyển tab mới nhất; lần cũ còn chờ tên thì bỏ. */
  const switching = useRef(0);
  /** Tab đã đóng, để lần chuyển còn chờ tên không quay về nó. */
  const closed = useRef(new Set<number>());
  /** Sang tab khác; `drop` là tab đóng sau khi rời nó. */
  const switchTo = (target: Tab, drop?: number) => {
    const turn = ++switching.current;
    if (target.id === tabs.active) return;
    const session = listing.session;
    const ids = !searching && !onMap ? [...selected] : [];
    const swap = (names: string[]) => {
      // Tab đích có thể đã bị đóng trong lúc hỏi tên.
      if (switching.current !== turn || closed.current.has(target.id)) return;
      const { key, desc, showHidden, filter } = view;
      // Chưa đọc xong thì lựa chọn và chỗ cuộn của tab này còn nằm ở lần khôi phục đang chờ.
      const pending = !searching && !onMap && restore.current?.path === path ? restore.current : undefined;
      const keep: Kept = { key, desc, showHidden, filter, group: view.group, mode, mapFilter, layout, names: pending?.names ?? names, top: pending?.top ?? scroller.current?.scrollTop ?? 0 };
      leave();
      tabs.activate(target.id, keep);
      if (drop !== undefined) tabs.remove(drop);
      const to = target.kept;
      setView({ key: to.key, desc: to.desc, filter: to.filter, showHidden: to.showHidden, group: to.group });
      setMode(to.mode);
      setLayout(to.layout);
      setMapFilter(to.mapFilter);
      // Không thứ gì của tab cũ được nhận lệnh trong tab mới.
      setSelected(new Set());
      setEditing(undefined);
      setItemMenu(undefined);
      setBlankMenu(undefined);
      deferred.current = undefined;
      stay.current = undefined;
      outdated.current = undefined;
      left.current = { ids: [], top: 0 };
      const next = target.history.now;
      const listed = !next.search && to.mode === "list";
      restore.current = listed ? { path: next.path, session, top: to.top, names: to.names } : undefined;
      // Cùng đường dẫn thì danh sách không tự mở lại.
      if (next.path === path) listing.reload();
    };
    if (session === undefined || !ids.length) return swap([]);
    void ipc.namesOf(session, ids).then(swap, () => swap([]));
  };
  const newTab = (at: string) => {
    const { key, desc, showHidden } = view;
    switchTo(tabs.add(at, { key, desc, showHidden, layout }));
  };
  /** Các tab đã đóng, mới nhất ở cuối, để mở lại. */
  const shut = useRef<{ path: string; kept: Partial<Kept> }[]>([]);
  const reopenTab = () => {
    const last = shut.current.pop();
    if (last) switchTo(tabs.add(last.path, last.kept));
  };
  /** `torn`: tab sang cửa sổ mới, không tính là đã đóng. */
  const closeTab = (tab: Tab, torn = false) => {
    if (tabs.tabs.length < 2) return void ipc.closeWindow().catch(failed);
    if (!torn) {
      const { key, desc, showHidden, group } = tab.id === tabs.active ? view : tab.kept;
      const kept = { key, desc, showHidden, group, layout: tab.id === tabs.active ? layout : tab.kept.layout };
      shut.current = [...shut.current.slice(-9), { path: tab.history.now.path, kept }];
    }
    if (tab.id !== tabs.active) return (closed.current.add(tab.id), tabs.remove(tab.id));
    const at = tabs.tabs.findIndex((t) => t.id === tab.id);
    switchTo(tabs.tabs[at + 1] ?? tabs.tabs[at - 1], tab.id);
  };
  const stepTab = (by: number) => {
    const at = tabs.tabs.findIndex((t) => t.id === tabs.active);
    switchTo(tabs.tabs[(at + by + tabs.tabs.length) % tabs.tabs.length]);
  };

  const failed = (e: SfeError) => setProblem(e.message);
  /** Thêm tab mà không chuyển sang. */
  const tabFor = (at: string) => {
    const { key, desc, showHidden } = view;
    tabs.add(at, { key, desc, showHidden, layout });
  };
  const newWindow = (at: string) => {
    setProblem("");
    ipc.newWindow(at).catch(failed);
  };
  /** Làm gì đó với đường dẫn của một dòng thư mục. */
  const withFolder = (row: Row, use: (full: string) => void) => {
    const session = rows.session;
    if (session === undefined || row.kind !== "folder") return;
    setProblem("");
    ipc.rowPath(session, row.id).then(use, failed);
  };
  const [pinsChanged, setPinsChanged] = useState(0);
  const pinned = () => setPinsChanged((n) => n + 1);

  useEffect(() => {
    if (!keepTabs) return;
    save({
      active: tabs.tabs.findIndex((t) => t.id === tabs.active),
      tabs: tabs.tabs.map((t) => {
        const { key, desc, showHidden } = t.id === tabs.active ? view : t.kept;
        return { path: t.history.now.path, key, desc, showHidden, layout: t.id === tabs.active ? layout : t.kept.layout };
      }),
    });
  }, [keepTabs, tabs.tabs, tabs.active, view.key, view.desc, view.showHidden, layout]);

  const open = (row: Row) => {
    const session = rows.session;
    if (session === undefined) return;
    setProblem("");
    // File ZIP mở như thư mục.
    if (row.kind === "folder" || row.ext.toLowerCase() === "zip")
      ipc.rowPath(session, row.id).then((full) => {
        if (current.current !== session) return;
        if (searching) setMode("list");
        go(full);
      }, failed);
    else if (row.ext.toLowerCase() === "lnk")
      ipc.linkFolder(session, row.id).then((target) => {
        if (current.current !== session) return;
        if (target === null) return void ipc.openItem(session, row.id).catch(failed);
        if (searching) setMode("list");
        go(target);
      }, failed);
    else openFile(session, row.id);
  };
  const openFile = (session: number, id: number) =>
    void ipc.openItem(session, id).catch((e: SfeError) => (e.code === "password" ? setLocked({ retry: () => openFile(session, id) }) : failed(e)));
  /** Mở thư mục chứa một kết quả và chọn sẵn nó. */
  const openContaining = (row: Row) => {
    const session = rows.session;
    if (session === undefined) return;
    setProblem("");
    ipc.rowPath(session, row.id).then((full) => {
      const parent = parentOf(full);
      if (!parent || current.current !== session) return;
      restore.current = { path: parent, names: [crumbs(full).at(-1)!.label] };
      setMode("list");
      leave();
      history.push(parent);
      // Danh sách của chính thư mục đang tìm vẫn đang mở, phải đọc lại thì mới chọn được.
      if (parent === path) listing.reload();
    }, failed);
  };
  /** Sang thư mục `folder` và chọn sẵn `name`. */
  const revealIn = (folder: string, name: string) => {
    restore.current = { path: folder, names: [name] };
    setMode("list");
    leave();
    history.push(folder);
  };
  /** Từ ô tìm sang kết quả đầu tiên. */
  const enterResults = () => {
    const { session, version } = rows;
    if (session === undefined || !rows.total || covered) return;
    scroller.current?.closest<HTMLElement>("[role=grid]")?.focus();
    setReveal({ at: 0, version });
    void rows.idsIn(0, 0).then((ids) => current.current === session && setSelected(new Set(ids)), () => {});
  };
  const tabTo = useRef<string>(undefined);
  const [clipTick, setClipTick] = useState(0);
  const [cutIds, setCutIds] = useState(new Set<number>());
  useEffect(() => {
    const focused = () => setClipTick((n) => n + 1);
    window.addEventListener("focus", focused);
    return () => window.removeEventListener("focus", focused);
  }, []);
  useEffect(() => {
    const session = rows.session;
    if (searching || session === undefined) return setCutIds(new Set());
    let stale = false;
    ipc.cutIds(session).then(
      (ids) => !stale && setCutIds(new Set(ids)),
      () => {},
    );
    return () => void (stale = true);
  }, [ipc, rows.session, rows.version, clipTick, searching]);
  const [types, setTypes] = useState<NewType[]>([]);
  useEffect(() => void ipc.newTypes().then(setTypes, () => {}), [ipc]);
  const [renaming, setRenaming] = useState<{ name: string }>();
  /** Vừa thả bằng chuột phải, đang đợi người dùng chọn việc. */
  const [dropped, setDropped] = useState<{ paths: string[]; target: DropTarget; at: Point }>();
  /** Việc đang đợi mật khẩu của file nén. */
  const [locked, setLocked] = useState<{ retry(): void }>();
  const ops = useFileOps({
    onPassword: (retry) => setLocked({ retry }),
    ipc,
    session: rows.session,
    ids: [...selected],
    path,
    searching,
    onMap,
    space: spaceRow && spaceSession !== undefined ? { session: spaceSession, id: spaceRow.id } : undefined,
    onError: setProblem,
    clipboardChanged: () => setClipTick((n) => n + 1),
    changed: (summary, from, edit) => {
      // Kết quả tìm kiếm và Bản đồ tự cập nhật; chỉ Danh sách phía sau là có thể cũ.
      if (searching || onMap) return void (outdated.current = listing.session);
      if (!samePath(from, path)) return;
      const again = () => {
        const next = tabTo.current;
        tabTo.current = undefined;
        if (next !== undefined) {
          // Tab khi đổi tên: đọc lại rồi mở ô đổi tên của mục kế.
          restore.current = { path, session: listing.session, names: [next], edit: true };
          listing.reload();
        } else if (summary?.names.length) {
          restore.current = { path, session: listing.session, names: summary.names, edit };
          listing.reload();
        } else reread([...selected], scroller.current?.scrollTop ?? 0);
      };
      if (editing !== undefined) deferred.current = again;
      else again();
    },
  });
  useDrop(ipc, onMap || atHome || searching ? undefined : rows.session, ops.drop, (paths) => {
    // Chỉ thư mục mới ghim được.
    void ipc.missingDirs(paths).then(async (missing) => {
      for (const at of paths.filter((p) => !missing.includes(p))) await ipc.pin(at);
      pinned();
    }).catch(failed);
  }, (paths, target, at) => setDropped({ paths, target, at }));
  const startRename = () => {
    if (!ops.can.rename) return;
    // Bản đồ không có dòng để gõ tại chỗ, nên hỏi bằng hộp thoại.
    if (onMap) setRenaming({ name: spaceRow!.name });
    else setEditing([...selected][0]);
  };
  /** Hộp đổi tên nhiều mục; chỉ đúng khi bảng còn ở phiên `session`. */
  const [cleaning, setCleaning] = useState<number>();
  const [renameMany, setRenameMany] = useState<{ session: number; items: RenameItem[] }>();
  const canRenameMany = !searching && !onMap && !atHome && selected.size > 1 && rows.session !== undefined;
  const askRenameMany = () => {
    const session = rows.session!;
    setProblem("");
    ipc.renameItems(session, [...selected]).then((items) => current.current === session && setRenameMany({ session, items }), failed);
  };
  const copyPaths = () => {
    const session = rows.session;
    if (session === undefined || !selected.size) return;
    void Promise.all([...selected].map((id) => ipc.rowPath(session, id)))
      .then((paths) => navigator.clipboard.writeText(paths.map((p) => `"${p}"`).join("\r\n")))
      .catch(() => setProblem("Không chép được đường dẫn."));
  };
  const contextMenu = (ids: number[], at: Point) => {
    if (rows.session === undefined) return;
    setProblem("");
    setItemMenu({ session: rows.session, ids, at });
  };
  /** Chờ một lệnh của Windows trên các mục `ids` rồi làm phần còn lại. */
  const shellCommand = (session: number, ids: number[], outcome: Promise<MenuOutcome>) => {
    setProblem("");
    // Đã sang Bản đồ thì không còn bảng: lấy vị trí nhớ lúc rời đi.
    const top = () => scroller.current?.scrollTop ?? (left.current.session === session ? left.current.top : 0);
    outcome.then(
      // Lệnh trong menu có thể đã đổi thư mục, nên đọc lại.
      async (outcome) => {
        if (current.current !== session) return;
        if (outcome === "delete") return ops.remove(ids);
        if (outcome === "rename") return setEditing(ids[0]);
        if (outcome === "paste") {
          if (searching) return setProblem("Hãy dán ở Danh sách.");
          const one = ids.length === 1 ? rows.find(ids[0]) : undefined;
          return ops.paste(one?.kind === "folder" ? one.id : undefined);
        }
        if (outcome !== "invoked") return;
        // Kết quả tìm kiếm tự cập nhật; chỉ Danh sách đang mở phía sau là có thể cũ.
        if (searching) return void (outdated.current = listing.session);
        const names = await ipc.namesOf(session, ids).catch(() => []);
        if (current.current !== session) return;
        restore.current = { path, session, top: top(), names };
        listing.reload();
      },
      failed,
    );
  };
  // Đang xem bên trong file ZIP (thư mục tên *.zip thì phần lõi vẫn coi là thư mục thường).
  const inZip = /\.zip(\\|$)/i.test(path);
  const itemMenuOf = ({ session, ids, at }: { session: number; ids: number[]; at: Point }) => {
    const one = ids.length === 1 ? rows.find(ids[0]) : undefined;
    const commands: Entry[] = [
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
            ...((one && ARCHIVES.includes(one.ext.toLowerCase())) || inZip
              ? [{ id: "extract", label: inZip ? "Giải nén mục đã chọn" : "Giải nén tất cả", run: () => ops.extract(ids) }]
              : []),
          ] as Entry[])),
      { id: "delete", label: "Xóa", icon: "trash", keys: "Delete", run: () => ops.remove(ids) },
    ];
    return (
      <ItemMenu
        key={`${session} ${ids} ${at.x} ${at.y}`}
        at={at}
        commands={commands} hidden={prefs.menuHidden}
        shell={{
          load: () => ipc.menuLoad(session, ids),
          release: (token) => ipc.menuRelease(token),
          run: (token, item) => shellCommand(session, ids, ipc.menuRun(session, ids, token, item)),
          properties: () => {
            setProblem("");
            ipc.fileProperties(session, ids).catch(failed);
          },
          full: () => shellCommand(session, ids, ipc.showContextMenu(session, ids)),
        }}
        onClose={() => setItemMenu(undefined)}
      />
    );
  };
  const dragOut = (ids: number[]) => {
    if (rows.session === undefined) return;
    setProblem("");
    ipc.startDrag(rows.session, ids).catch(failed);
  };
  /** Enter trên nhiều mục: file mở bằng chương trình của nó, thư mục mở ở tab mới. */
  const openSelected = () => {
    const session = rows.session;
    if (session === undefined) return;
    if (selected.size > OPEN_AT_ONCE) return setProblem(`Chọn tối đa ${OPEN_AT_ONCE} mục để mở cùng lúc.`);
    setProblem("");
    for (const id of selected) {
      const row = rows.find(id);
      if (row && (row.kind === "folder" || row.ext.toLowerCase() === "zip")) ipc.rowPath(session, id).then(tabFor, failed);
      else ipc.openItem(session, id).catch(failed);
    }
  };
  const sortBy = (key: SortKey) => choose({ key, desc: view.key === key ? !view.desc : key !== "name" });

  // Xóa vĩnh viễn hỏi trước; giữ đúng các mục lúc hỏi.
  const [doomed, setDoomed] = useState<{ session: number; ids: number[]; what: string }>();
  const askDestroy = () => {
    const session = rows.session;
    if (session === undefined || !selected.size) return;
    const ids = [...selected];
    const what = ids.length === 1 ? `“${rows.find(ids[0])?.name ?? "mục đang chọn"}”` : `${ids.length.toLocaleString("vi-VN")} mục`;
    setDoomed({ session, ids, what });
  };

  const [palette, setPalette] = useState(false);
  const [peeking, setPeeking] = useState(false);
  // Chỉ xem được đúng một mục của bảng; chọn khác đi thì đóng.
  useEffect(() => {
    if (selected.size !== 1 || onMap || atHome) setPeeking(false);
  }, [selected, onMap, atHome]);
  // Terminal mở ở thư mục đang xem, kể cả lúc đang tìm.
  const canTerminal = !atHome && !onMap && !inZip && listing.session !== undefined;
  const terminal = () => {
    setProblem("");
    ipc.openTerminal(listing.session!).catch(failed);
  };

  /** Khung thứ hai, mở ở thư mục lúc bật. */
  const [dual, setDual] = useState<{ start: string; active: boolean }>();
  const sidePane = useRef<SideHandle>(null);
  const [sideStatus, setSideStatus] = useState("");
  // Hai khung chỉ có nghĩa khi khung chính là một danh sách thư mục.
  const dualShown = dual && !atHome && !onMap && !searching;
  const toggleDual = () => {
    if (dual) setDual(undefined);
    else if (!atHome) {
      show("list");
      setDual({ start: path, active: false });
    }
  };
  const focusPane = (side: boolean) => dual && dual.active !== side && setDual({ ...dual, active: side });
  /** Chép hay chuyển các mục của phiên `from` vào thư mục của phiên `to`. */
  const transfer = (from: number, ids: number[], to: number | undefined, move: boolean) => {
    if (to === undefined || !ids.length) return;
    setProblem("");
    Promise.all(ids.map((id) => ipc.rowPath(from, id)))
      .then((paths) => ipc.fileDrop(paths, { session: to }, move ? "move" : "copy"))
      .then((summary) => setSideStatus(summary.message), failed);
  };
  const sendAcross = (move: boolean) => {
    if (rows.session !== undefined) transfer(rows.session, [...selected], sidePane.current?.session, move);
  };

  /** Lệnh ứng với phím, nếu phím đó đang dành cho file. */
  const fileKey = (e: KeyboardEvent): (() => void) | undefined => {
    if (atHome || settingsOpen || e.repeat || e.defaultPrevented || e.metaKey) return;
    if (e.altKey) {
      if (e.shiftKey && e.key.toLowerCase() === "p") return () => changePrefs({ ...prefs, details: !prefs.details });
      const session = rows.session;
      if (e.key !== "Enter" || e.ctrlKey || onMap || session === undefined || !selected.size) return;
      return () => void ipc.fileProperties(session, [...selected]).catch(failed);
    }
    // Trong ô nhập, hộp thoại hay khung Chi tiết thì các phím này là của chữ.
    if ((e.target as HTMLElement).closest?.("input, textarea, select, iframe, [role=dialog], [role=menu], aside[aria-label='Chi tiết']")) return;
    const key = e.key.toLowerCase();
    if (e.ctrlKey) {
      if (e.shiftKey) {
        if (key === "c") return onMap ? undefined : copyPaths;
        if (key === "v") return queuePaste;
        return key === "n" ? () => ops.create(true) : undefined;
      }
      if (key === "c") return () => ops.copy(false);
      if (key === "x") return () => ops.copy(true);
      if (key === "v") return () => ops.paste();
      if (key === "z") return ops.undo;
      if (key === "y") return ops.redo;
      return;
    }
    if (e.shiftKey) return key === "delete" && !onMap ? askDestroy : undefined;
    if (key === "delete") return () => ops.remove();
    if (key === "f2") return startRename;
  };

  const [labels, setLabels] = useState<Record<string, string>>({});
  const readLabels = () => void ipc.labels().then(setLabels, () => {});
  useEffect(readLabels, [ipc]);
  const labelOf = (row: { folder?: string | null; name: string }) => labels[labelKey([path.replace(/\\+$/, ""), row.folder, row.name].filter(Boolean).join("\\"))];
  const setLabel = (color: string | null) => {
    if (rows.session === undefined || !selected.size) return;
    ipc.setLabels(rows.session, [...selected], color).then(readLabels, failed);
  };

  /** Việc của Rust báo kết quả ở dòng trạng thái. */
  const report = (work: Promise<{ message: string }>) => {
    setProblem("");
    work.then((summary) => setProblem(summary.message), failed);
  };
  const [finding, setFinding] = useState(false);
  const [comparing, setComparing] = useState<{ left: string; right: string }>();
  const compare = () => {
    const right = sidePane.current?.path;
    if (right) setComparing({ left: path, right });
  };
  const flatView = () => {
    search();
    history.update({ query: "file:" });
  };
  const showLabelled = () => {
    keepDeep.current = !searching;
    search();
    searchDeep({ query: "", path, kind: "labels" });
  };

  const [shelf, setShelf] = useState(loadShelf);
  const changeShelf = (next: string[]) => (setShelf(next), saveShelf(next));
  const shelve = () => {
    const session = rows.session;
    if (session === undefined || !selected.size) return;
    Promise.all([...selected].map((id) => ipc.rowPath(session, id))).then((paths) => changeShelf([...new Set([...shelf, ...paths])]), failed);
  };
  const dropShelf = (effect: "copy" | "move") => {
    setProblem("");
    ipc.fileDrop(shelf, { session: listing.session }, effect).then((summary) => {
      setProblem(summary.message);
      if (effect === "move") changeShelf([]);
    }, failed);
  };

  const [userCommands, setUserCommands] = useState<UserCommand[]>([]);
  useEffect(() => void ipc.userCommands().then(setUserCommands, () => {}), [ipc]);
  const runUserCommand = (name: string) => {
    if (listing.session === undefined) return;
    setProblem("");
    const ids = !searching && !onMap ? [...selected] : [];
    ipc.runUserCommand(listing.session, ids, name).catch(failed);
  };

  /** Số đợt "Dán vào hàng đợi" chưa xong. */
  const [queued, setQueued] = useState(0);
  const queuePaste = () => {
    if (atHome || searching || listing.session === undefined) return;
    setProblem("");
    setQueued((n) => n + 1);
    ipc.queuePaste(listing.session).then(setProblem, failed).finally(() => setQueued((n) => n - 1));
  };

  const [git, setGit] = useState<{ path: string; status: GitStatus }>();
  useEffect(() => {
    if (!prefs.git || atHome) return setGit(undefined);
    let stale = false;
    // Thư mục đổi liên tục thì đợi yên rồi mới chạy git.
    const wait = setTimeout(() => {
      ipc.gitStatus(path).then(
        (status) => !stale && setGit(status ? { path, status } : undefined),
        () => !stale && setGit(undefined),
      );
    }, 400);
    return () => {
      stale = true;
      clearTimeout(wait);
    };
  }, [ipc, path, prefs.git, listing.version]);
  const gitShown = git && git.path === path && !searching ? git.status : undefined;
  const gitOf = (row: { name: string }) => gitShown?.entries[row.name.toLowerCase()];

  const [converting, setConverting] = useState<{ session: number; ids: number[] }>();
  const askConvert = () => {
    const session = rows.session;
    if (session === undefined) return;
    const ids = [...selected].filter((id) => IMAGES.includes(rows.find(id)?.ext.toLowerCase() ?? ""));
    if (ids.length) setConverting({ session, ids });
    else setProblem("Chọn ảnh cần đổi trước.");
  };

  const columns = !!prefs.miller && !atHome && !onMap && !searching && !dualShown;
  const columnView: View = { key: "name", desc: false, filter: "", showHidden: view.showHidden, showSystem: prefs.showSystem };
  const above = columns ? parentOf(path) : undefined;
  const nameOf = (full: string) => full.replace(/\\+$/, "").split("\\").pop();
  const openFromColumn = (session: number, id: number) => void ipc.openItem(session, id).catch(failed);

  /** Hộp thoại đang hỏi: mọi thứ phía sau đứng yên. */
  const asking = (!!doomed && doomed.session === rows.session) || (!!renaming && onMap) || !!locked || palette || !!converting || finding || !!comparing || (cleaning !== undefined && cleaning === rows.session) || (!!renameMany && renameMany.session === rows.session);
  // Phím tắt chung. Chặn cả phím của WebView2: F5 tải lại trang, Ctrl F mở ô tìm của trình duyệt.
  const shortcut = (raw: KeyboardEvent) => {
    let e = raw;
    if (!settingsOpen && !asking) {
      const to = translate(raw, prefs.keys ?? {});
      if (!to) return raw.preventDefault();
      if (to !== raw) {
        const { code, metaKey, repeat, isComposing, defaultPrevented, target } = raw;
        const held = { code, metaKey, repeat, isComposing, defaultPrevented, target };
        e = { ...held, ...to, preventDefault: () => raw.preventDefault(), stopPropagation: () => raw.stopPropagation() } as KeyboardEvent;
      }
    }
    const key = e.key.toLowerCase();
    const target = e.target as HTMLElement;
    const typing = !!target.closest?.("input, textarea, select, [role=dialog]");
    // Windows gửi AltGr thành Ctrl+Alt; đó là gõ ký tự, không phải phím tắt.
    const ctrl = e.ctrlKey && !e.altKey;
    const alt = e.altKey && !e.ctrlKey;
    if (asking) {
      const inside = !!target.closest?.("[role=dialog]");
      // Vẫn chặn phím của WebView2; con trỏ lọt ra ngoài thì không phím nào tới được phía sau.
      const browser = key === "f3" || key === "f5" || (ctrl && "defgklnprtw".includes(key)) || (alt && key.startsWith("arrow"));
      if (browser || !inside) e.preventDefault();
      if (inside) return;
      e.stopPropagation();
      if (key === "escape") (setDoomed(undefined), setRenaming(undefined), setLocked(undefined), setPalette(false), setRenameMany(undefined));
      if (key === "tab") document.querySelector<HTMLElement>("[role=dialog] input, [role=dialog] button.secondary")?.focus();
      return;
    }
    // Đang mở Cài đặt hay menu thì vẫn chặn phím của WebView2 nhưng không làm gì phía sau.
    const inMenu = !!target.closest?.("[role=menu]");
    const run = (action: () => void) => {
      e.preventDefault();
      if (!settingsOpen && !inMenu) action();
    };
    // Khung thứ hai đang được dùng thì phím file và phím đi lại là của nó.
    if (dualShown && !typing && !inMenu && !settingsOpen && !e.metaKey) {
      if (dual.active && sidePane.current?.key(e)) return e.preventDefault();
      if (!dual.active && key === "f6" && !e.ctrlKey && !e.altKey) return run(() => sendAcross(e.shiftKey));
    }
    const digit = ctrl && e.shiftKey ? /^Digit([1-9])$/.exec(e.code)?.[1] : undefined;
    const picked = digit && (Object.keys(LAYOUTS) as Layout[]).find((name) => LAYOUTS[name].digit === digit);
    if (picked && !atHome) return run(() => choose({ layout: picked }));
    const onFile = fileKey(e);
    if (onFile) run(onFile);
    else if (ctrl && e.shiftKey && key === "p") run(() => setPalette(true));
    else if (ctrl && e.shiftKey && key === "t") run(reopenTab);
    else if (ctrl && e.shiftKey && key === "d") run(toggleDual);
    else if (peeking && !typing && (key === "escape" || key === " ")) run(() => setPeeking(false));
    else if (ctrl && key === "t") run(() => newTab(path));
    else if (ctrl && key === "n" && !e.shiftKey) run(() => newWindow(path));
    else if (ctrl && key === "w") run(() => closeTab(tabs.tabs.find((t) => t.id === tabs.active)!));
    else if (ctrl && key === "tab") run(() => stepTab(e.shiftKey ? -1 : 1));
    else if (key === "f5" || (ctrl && key === "r")) run(reload);
    else if ((ctrl && (key === "f" || key === "e")) || key === "f3") run(searching ? search : () => setFilterRequest((n) => n + 1));
    else if (ctrl && key === "k") run(search);
    else if (key === "f4" && !alt && !ctrl) run(() => setEditRequest((n) => n + 1));
    else if (key === "f11") run(() => void ipc.toggleFullscreen().catch(failed));
    else if ((ctrl && key === "l") || (alt && key === "d")) run(() => setEditRequest((n) => n + 1));
    else if (alt && key === "arrowleft") run(back);
    else if (alt && key === "arrowright") run(forward);
    else if (alt && key === "arrowup") run(up);
    else if (key === "escape" && settingsOpen) {
      e.preventDefault();
      setSettingsOpen(false);
    } else if (key === "escape" && searching && !e.isComposing && (!typing || target.closest(".search"))) run(closeSearch);
    else if (key === "backspace" && !typing && !settingsOpen) run(up);
  };
  const latest = useRef(shortcut);
  latest.current = shortcut;
  useEffect(() => {
    const listen = (e: KeyboardEvent) => latest.current(e);
    // Bắt trước danh sách, để Esc đóng Cài đặt chứ không bỏ chọn.
    window.addEventListener("keydown", listen, true);
    return () => window.removeEventListener("keydown", listen, true);
  }, []);

  // Ctrl lăn chuột: đổi cỡ như File Explorer, và không để WebView2 phóng to cả trang.
  const rolled = useRef(0);
  const zoom = (e: WheelEvent) => {
    if (!e.ctrlKey) return;
    e.preventDefault();
    if (atHome || onMap || settingsOpen || asking) return;
    // Bàn rê gửi nhiều nấc nhỏ: gom đủ một nấc chuột rồi mới đổi.
    rolled.current += e.deltaY;
    if (Math.abs(rolled.current) < WHEEL_NOTCH) return;
    const to = ZOOM_STEPS[ZOOM_STEPS.indexOf(layout) - Math.sign(rolled.current)];
    rolled.current = 0;
    if (to) choose({ layout: to });
  };
  const latestZoom = useRef(zoom);
  latestZoom.current = zoom;
  useEffect(() => {
    const listen = (e: WheelEvent) => latestZoom.current(e);
    window.addEventListener("wheel", listen, { passive: false });
    return () => window.removeEventListener("wheel", listen);
  }, []);

  useEffect(() => {
    window.addEventListener("pointerdown", ripple);
    return () => window.removeEventListener("pointerdown", ripple);
  }, []);

  // Đổi thư mục thì danh sách hiện dần; đọc lại cùng thư mục thì đứng yên.
  const shownPath = useRef(path);
  useEffect(() => {
    if (listing.session === undefined || shownPath.current === path) return;
    shownPath.current = path;
    play(scroller.current, [{ opacity: 0, transform: "translateY(8px)" }, { opacity: 1, transform: "none" }], { duration: 200 });
  }, [listing.session]);

  const empty = listing.done && listing.total === 0;
  const { error } = rows;
  // Câu tìm sai ngay từ lúc mở thì chưa có kết quả nào, nên cũng coi như trống.
  const blank = !query.trim() || (!!found.queryError && !found.total);
  const one = selected.size === 1 ? rows.find([...selected][0]) : undefined;
  const zipActions = searching || onMap
    ? []
    : inZip
      ? [{ label: "Giải nén", run: () => ops.extract([...selected]) }]
      : [
          ...(selected.size ? [{ label: "Nén", run: () => ops.compress([...selected]) }] : []),
          ...(one?.kind === "file" && ARCHIVES.includes(one.ext.toLowerCase()) ? [{ label: "Giải nén", run: () => ops.extract([one.id]) }] : []),
        ];
  const [targets, setTargets] = useState<string[]>([]);
  useEffect(() => void ipc.sendTargets().then(setTargets, () => {}), [ipc]);
  const sends: Entry[] = targets.map((target) => ({
    label: target.replace(/\.[^.]+$/, ""),
    run: () => {
      if (rows.session !== undefined) void ipc.sendTo(rows.session, [...selected], target).catch(failed);
    },
  }));
  const shareActions =
    searching || onMap || inZip || rows.session === undefined || !selected.size
      ? []
      : [
          { label: "Chia sẻ", run: () => void ipc.shareItems(rows.session!, [...selected]).catch(failed) },
          ...(one?.kind === "file" ? [{ label: "Mở bằng", run: () => void ipc.openWith(rows.session!, one.id).catch(failed) }] : []),
        ];
  const selectAll = (invert: boolean) => {
    const session = rows.session;
    if (session === undefined || !rows.total) return;
    void rows.idsIn(0, rows.total - 1).then(
      (ids) => current.current === session && setSelected(new Set(invert ? ids.filter((id) => !selected.has(id)) : ids)),
      () => {},
    );
  };
  const picks: Entry[] = [
    { label: "Chọn tất cả", keys: "Ctrl A", run: () => selectAll(false) },
    { label: "Bỏ chọn", keys: "Esc", disabled: !selected.size, run: () => setSelected(new Set()) },
    { label: "Đảo lựa chọn", run: () => selectAll(true) },
  ];
  const views: Entry[] = [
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
          ...(
            [
              ["name", "Tên"],
              ["modified", "Ngày sửa"],
              ["created", "Ngày tạo"],
              ["type", "Loại"],
              ["size", "Dung lượng"],
            ] as const
          ).map(([key, label]) => ({ label: `Sắp theo ${label}`, checked: view.key === key, run: () => sortBy(key) })),
        ] as Entry[])),
    "-",
    ...(
      [
        [undefined, "Không nhóm"],
        ["name", "Nhóm theo Tên"],
        ["modified", "Nhóm theo Ngày sửa"],
        ["type", "Nhóm theo Loại"],
        ["size", "Nhóm theo Dung lượng"],
      ] as const
    ).map(([group, label]) => ({ label, checked: view.group === group, run: () => choose({ group }) })),
    "-",
    { label: "Dung lượng thư mục", checked: !!prefs.folderSizes, run: () => changePrefs({ ...prefs, folderSizes: !prefs.folderSizes }) },
    { label: "Dọn thư mục này…", disabled: !ops.can.create, run: () => setCleaning(rows.session) },
    { label: "Tìm file trùng…", disabled: atHome, run: () => setFinding(true) },
    { label: "Xem phẳng cả thư mục con", disabled: atHome, run: flatView },
    { label: "Mục có nhãn trong thư mục này", disabled: atHome, run: showLabelled },
    { label: "So sánh hai khung…", disabled: !dualShown, run: compare },
    { label: "Trạng thái Git", checked: !!prefs.git, run: () => changePrefs({ ...prefs, git: !prefs.git }) },
    { label: "Cột lồng nhau", checked: !!prefs.miller, run: () => changePrefs({ ...prefs, miller: !prefs.miller }) },
  ];
  const commands = (): Command[] => {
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
          { label: "Thêm vào giá tạm", disabled: onMap || !selected.size, run: shelve },
          ...LABELS.map(([color, name]) => ({ label: `Nhãn: ${name}`, disabled: onMap || !selected.size, run: () => setLabel(color) })),
          { label: "Bỏ nhãn", disabled: onMap || !selected.size, run: () => setLabel(null) },
          { label: "Dán vào hàng đợi", keys: "Ctrl Shift V", disabled: searching, run: queuePaste },
          { label: "Đổi định dạng và cỡ ảnh…", disabled: onMap || !selected.size, run: askConvert },
          ...userCommands.map((c) => ({ label: `Chạy: ${c.name}`, run: () => runUserCommand(c.name) })),
          { label: dual ? "Đóng khung thứ hai" : "Hai khung cạnh nhau", keys: "Ctrl Shift D", run: toggleDual },
          { label: "Mở Terminal tại đây", disabled: !canTerminal, run: terminal },
          { label: "Tìm trong thư mục con", keys: "Ctrl K", run: search },
          { label: "Lọc thư mục đang xem", keys: "Ctrl F", run: () => setFilterRequest((n) => n + 1) },
          ...zipActions,
          ...shareActions,
          ...(picks as Command[]),
          ...(views.filter((v) => v !== "-") as Command[]).map((v) => ({ ...v, label: LAYOUTS_NAMES.has(v.label) ? `Kiểu xem: ${v.label}` : v.label })),
          { label: "Bản đồ dung lượng", run: () => show("map") },
          { label: "Danh sách", run: () => show("list") },
          { label: view.showHidden ? "Ẩn file ẩn" : "Hiện file ẩn", run: () => setView((v) => ({ ...v, showHidden: !v.showHidden })) },
          { label: prefs.details ? "Ẩn khung chi tiết" : "Hiện khung chi tiết", keys: "Alt Shift P", run: () => changePrefs({ ...prefs, details: !prefs.details }) },
        ];
    const all: Command[] = [
      { label: "Tab mới", keys: "Ctrl T", run: () => newTab(path) },
      { label: "Đóng tab", keys: "Ctrl W", run: () => closeTab(tabs.tabs.find((t) => t.id === tabs.active)!) },
      { label: "Mở lại tab vừa đóng", keys: "Ctrl Shift T", disabled: !shut.current.length, run: reopenTab },
      { label: "Cửa sổ mới", keys: "Ctrl N", run: () => newWindow(path) },
      { label: "Lên thư mục cha", keys: "Alt ↑", disabled: !parentOf(path), run: up },
      { label: "Quay lại", keys: "Alt ←", disabled: !history.canBack, run: back },
      { label: "Tiến tới", keys: "Alt →", disabled: !history.canForward, run: forward },
      { label: "Đọc lại", keys: "F5", run: reload },
      { label: "Đi tới đường dẫn", keys: "Ctrl L", run: () => setEditRequest((n) => n + 1) },
      { label: "Trang chủ", run: () => go(HOME) },
      { label: "Thùng rác", run: () => go(BIN) },
      { label: "Thư viện ảnh", run: () => go(GALLERY) },
      { label: "Mạng", run: () => go(NET) },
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
  };
  const table = (
    <FileTable
      inactive={!!dualShown && dual.active}
      onPeek={() => setPeeking(true)}
      folderSizes={prefs.folderSizes}
      labelOf={labelOf}
      gitOf={gitOf}
      key={searching ? "search" : "list"}
      listing={rows}
      scroller={scroller}
      selected={selected}
      onSelect={setSelected}
      onOpen={open}
      onOpenMany={openSelected}
      onMiddle={(row) => withFolder(row, tabFor)}
      onContextMenu={contextMenu}
      onDragOut={dragOut}
      sort={view}
      onSort={sortBy}
      reveal={reveal}
      editing={editing}
      cut={cutIds}
      onEdit={(row, name, next) => {
        setEditing(undefined);
        if (next) {
          // Không đổi gì thì sang ngay; có đổi thì đợi đổi xong, vì đọc lại đổi `id`.
          if (name === null) setEditing(next.id);
          else tabTo.current = next.name;
        }
        // Đổi tên xong thì chính lệnh đó đọc lại; bỏ thì làm nốt lần đọc đã hoãn.
        const waiting = deferred.current;
        deferred.current = undefined;
        if (name !== null) ops.rename(row.id, name);
        else waiting?.();
        // Trả con trỏ cho bảng để phím mũi tên chạy tiếp.
        scroller.current?.closest<HTMLElement>("[role=grid]")?.focus();
      }}
      onBlankMenu={searching ? undefined : setBlankMenu}
      showFolder={searching}
      hideExt={prefs.hideExt}
      layout={layout}
      ipc={ipc}
      columnSet={prefs.columns}
      onColumns={(columns) => changePrefs({ ...prefs, columns })}
      group={searching ? undefined : view.group}
      checkboxes={prefs.checkboxes}
      onReveal={searching ? openContaining : undefined}
    />
  );
  return (
    <div
      className="app"
      // Menu mặc định của WebView2 có "Tải lại", không dùng được ở đây.
      onContextMenu={(e) => !(e.target as HTMLElement).closest("input, textarea") && e.preventDefault()}
    >
      <Backdrop />
      <TabStrip ipc={ipc} tabs={tabs.tabs} active={tabs.active} onPick={switchTo} onClose={closeTab} onNew={() => newTab(path)} onMove={tabs.move} onTear={(tab) => {
        // Chỉ một tab thì cửa sổ này đã là cửa sổ của nó.
        if (tabs.tabs.length < 2) return;
        newWindow(tab.history.now.path);
        closeTab(tab, true);
      }}
        onError={failed}
      />
      <TopBar
        path={path}
        backList={history.backList}
        forwardList={history.forwardList}
        filter={onMap ? mapFilter : view.filter}
        showHidden={view.showHidden}
        mode={searching ? undefined : mode}
        editRequest={editRequest}
        filterRequest={filterRequest}
        onBack={back}
        onForward={forward}
        onJump={jumpTo}
        suggest={(text) => ipc.suggest(text, view.showHidden)}
        subfolders={(folder) => ipc.subfolders(folder, view.showHidden)}
        onTyped={goTyped}
        onUp={up}
        onGo={go}
        onNewTab={tabFor}
        search={
          searching
            ? {
                query,
                error: found.queryError,
                focusRequest: searchRequest,
                onQuery: (query) => history.update({ query }),
                onDown: enterResults,
                onClose: closeSearch,
              }
            : undefined
        }
        onSearch={search}
        onFilter={(filter) => (onMap ? setMapFilter(filter) : setView((v) => ({ ...v, filter })))}
        onToggleHidden={() => setView((v) => ({ ...v, showHidden: !v.showHidden }))}
        onReload={reload}
        onSettings={() => setSettingsOpen((v) => !v)}
        onMode={show}
      />
      <DefaultPrompt explorer={explorer} />
      {!atHome && <CommandBar
          ops={ops}
          types={types}
          zip={[
            ...zipActions,
            ...shareActions,
            ...(canRenameMany ? [{ label: "Đổi tên nhiều…", run: askRenameMany }] : []),
            ...(canTerminal && !searching ? [{ label: "Terminal", run: terminal }] : []),
            ...(dualShown && selected.size
              ? [
                  { label: "Chép ▶", run: () => sendAcross(false) },
                  { label: "Chuyển ▶", run: () => sendAcross(true) },
                ]
              : []),
            ...(!onMap && !searching ? [{ label: dual ? "Một khung" : "Hai khung", run: toggleDual }] : []),
            { label: prefs.details ? "Ẩn chi tiết" : "Hiện chi tiết", run: () => changePrefs({ ...prefs, details: !prefs.details }) },
          ]}
          onRename={startRename}
          menus={
            onMap
              ? []
              : [
                  ...(shareActions.length && sends.length ? [{ label: "Gửi đến", entries: sends }] : []),
                  { label: "Chọn", entries: picks },
                  { label: "Kiểu xem", entries: views },
                ]
          }
        />}
      <main
        className={dualShown ? "dual" : columns ? "miller" : undefined}
        onPointerDownCapture={(e) => focusPane(!!(e.target as HTMLElement).closest(".side-pane"))}
      >
        <Sidebar ipc={ipc} path={path} showHidden={view.showHidden} pins={pinsChanged} onGo={go} onNewTab={tabFor} onNewWindow={newWindow} onPinned={pinned} onError={setProblem} />
        {above && <Column ipc={ipc} path={above} pane={2} view={columnView} current={nameOf(path)} label="Cột thư mục cha" onGo={go} onOpen={openFromColumn} />}
        {path === NET ? (
          <ShellBrowser ipc={ipc} reload={homeReload} onGo={go} onNewTab={tabFor} onError={setProblem} />
        ) : path === GALLERY ? (
          <Gallery ipc={ipc} reload={homeReload} onReveal={revealIn} onError={setProblem} />
        ) : path === BIN ? (
          <RecycleBin ipc={ipc} reload={homeReload} onError={setProblem} />
        ) : atHome ? (
          <Home ipc={ipc} reload={homeReload} pins={pinsChanged} onGo={go} onNewTab={tabFor} onReveal={revealIn} onError={setProblem} />
        ) : onMap ? (
          // Cả hai đều nghe phím trên `window`, nên không bao giờ gắn cùng lúc.
          <SpaceMap key={tabs.active} ipc={ipc} path={path} filter={mapFilter} theme={theme} reload={mapReload} focus={mapFocus} menuHidden={prefs.menuHidden} onGo={go} onSelect={(row, session) => {
              setSpaceRow(row);
              setSpaceSession(session);
            }}
            onCommand={(outcome, tile) => {
              if (outcome === "delete") ops.removeTile(tile);
              else if (outcome === "cut" || outcome === "copy") ops.copyTile(tile, outcome === "cut");
              else if (outcome === "paste" || outcome === "rename") setProblem("Hãy dán và đổi tên ở Danh sách.");
            }}
            onProblem={setProblem}
          />
        ) : error ? (
          <div className="state">
            <Art name="error" />
            <p>{error.message}</p>
            <div className="actions">
              <button type="button" className="primary" onClick={rows.reload}>
                Thử lại
              </button>
              {searching && parentOf(path) && (
                <button type="button" className="secondary" onClick={up}>
                  Lên thư mục cha
                </button>
              )}
            </div>
          </div>
        ) : searching ? (
          <div className="results">
            {!blank && !deep && (
              <div className="deep-bar">
                <button type="button" className="secondary" onClick={() => searchDeep({ query, path })}>
                  Tìm trong nội dung file
                </button>
                <button type="button" className="secondary" onClick={() => searchDeep({ query, path: null })}>
                  Tìm trên cả máy
                </button>
                <button type="button" className="secondary" onClick={() => searchDeep({ query, path, kind: "images" })}>
                  Tìm chữ trong ảnh
                </button>
                <button type="button" className="secondary" onClick={() => searchDeep({ query, path, kind: "meaning" })}>
                  Tìm theo nghĩa
                </button>
                <button type="button" className="secondary" aria-pressed={searches.saved.includes(query.trim())} onClick={() => setSearches((all) => toggled(all, query.trim()))}>
                  {searches.saved.includes(query.trim()) ? "Bỏ lưu câu tìm" : "Lưu câu tìm"}
                </button>
              </div>
            )}
            {!blank && !deep && <Understood key={query} query={query} onApply={(next) => history.update({ query: next })} />}
            {deep ? (
              <DeepSearch ipc={ipc} deep={deep} onGo={go} onReveal={revealIn} onClose={() => setDeep(undefined)} onError={setProblem} />
            ) : (
              <>
            <SearchStatus found={found} blank={blank} onShowHidden={() => setView((v) => ({ ...v, showHidden: true }))} />
            {blank ? (
              <SearchHints searches={searches} onPick={(picked) => history.update({ query: picked })} />
            ) : found.total ? (
              table
            ) : (
              <div className="state">
                {found.done && <Art name="nomatch" />}
                <p>{found.done ? `Không có mục nào khớp “${query}”` : "Đang đọc, chưa thấy mục nào khớp"}</p>
              </div>
            )}
              </>
            )}
          </div>
        ) : empty ? (
          <div
            className="state"
            onContextMenu={(e) => {
              e.preventDefault();
              setBlankMenu({ x: e.clientX, y: e.clientY });
            }}
          >
            <Art name={view.filter ? "nomatch" : "empty"} />
            <p>{view.filter ? `Không có mục nào khớp “${view.filter}”` : "Thư mục này đang trống"}</p>
          </div>
        ) : (
          table
        )}
        {dualShown && (
            <SidePane
              ipc={ipc}
              start={dual.start}
              active={dual.active}
              showHidden={view.showHidden}
              showSystem={!!prefs.showSystem}
              hideExt={prefs.hideExt}
              folderSizes={prefs.folderSizes}
              handle={sidePane}
              onSend={(from, ids, move) => transfer(from, ids, rows.session, move)}
              onError={setProblem}
              onStatus={setSideStatus}
              onPassword={(retry) => setLocked({ retry })}
            />
        )}
        {columns && one?.kind === "folder" && (
          <Column ipc={ipc} path={`${path.replace(/\\$/, "")}\\${one.name}`} pane={3} view={columnView} label="Cột bên trong mục đang chọn" onGo={go} onOpen={openFromColumn} />
        )}
        {!atHome && !dualShown && prefs.details && <Details width={prefs.detailsWidth} onResize={(detailsWidth) => changePrefs({ ...prefs, detailsWidth })} ipc={ipc} theme={theme} one={viewed} count={selected.size} space={spaceRow} map={onMap} filtered={!!mapFilter.trim()} label={viewed && labelOf(viewed.row)} onLabel={viewed && !onMap ? setLabel : undefined} />}
      </main>
      {itemMenu && !onMap && itemMenu.session === rows.session && itemMenuOf(itemMenu)}
      {doomed && doomed.session === rows.session && (
        <ConfirmDialog
          title="Xóa vĩnh viễn"
          text={`Xóa vĩnh viễn ${doomed.what}? Việc này không qua Thùng rác và không hoàn tác được.`}
          action="Xóa vĩnh viễn"
          onConfirm={() => (ops.destroy(doomed.session, doomed.ids), setDoomed(undefined))}
          onClose={() => setDoomed(undefined)}
        />
      )}
      {renaming && onMap && (
        <PromptDialog
          title="Đổi tên"
          value={renaming.name}
          onDone={(name) => (setRenaming(undefined), ops.rename(0, name))}
          onClose={() => setRenaming(undefined)}
        />
      )}
      {locked && (
        <PromptDialog
          title="File nén có mật khẩu"
          label="Mật khẩu"
          action="Mở"
          secret
          value=""
          onDone={(password) => {
            setLocked(undefined);
            void ipc.zipPassword(password).then(locked.retry, failed);
          }}
          onClose={() => setLocked(undefined)}
        />
      )}
      {dropped && (
        <Menu
          at={dropped.at}
          label="Thả vào đây"
          entries={[
            ...(
              [
                ["copy", "Chép vào đây"],
                ["move", "Di chuyển vào đây"],
                ["link", "Tạo lối tắt ở đây"],
              ] as const
            ).map(([effect, label]) => ({ label, run: () => ops.drop(dropped.paths, dropped.target, effect) })),
            "-",
            { label: "Hủy", run: () => {} },
          ]}
          onClose={() => setDropped(undefined)}
        />
      )}
      {cleaning !== undefined && cleaning === rows.session && (
        <CleanupDialog
          ipc={ipc}
          session={cleaning}
          onClose={() => setCleaning(undefined)}
          onApply={(names) => {
            setCleaning(undefined);
            ops.cleanup(cleaning, names);
          }}
        />
      )}
      {converting && (
        <ImagesDialog
          count={converting.ids.length}
          onClose={() => setConverting(undefined)}
          onApply={(format, maxSide) => {
            setConverting(undefined);
            setProblem("Đang đổi ảnh…");
            ipc.convertImages(converting.session, converting.ids, format, maxSide).then(setProblem, failed);
          }}
        />
      )}
      {finding && (
        <DuplicatesDialog
          ipc={ipc}
          path={path}
          onClose={() => setFinding(false)}
          onApply={(chosen) => {
            setFinding(false);
            report(ipc.deleteDuplicates(chosen));
          }}
        />
      )}
      {comparing && (
        <CompareDialog
          ipc={ipc}
          left={comparing.left}
          right={comparing.right}
          onClose={() => setComparing(undefined)}
          onSync={(from, to, rels) => {
            setComparing(undefined);
            report(ipc.syncFolders(from, to, rels));
          }}
        />
      )}
      {renameMany && renameMany.session === rows.session && (
        <RenameDialog
          items={renameMany.items}
          onDone={(names) => {
            setRenameMany(undefined);
            ops.renameList(renameMany.session, renameMany.items.map((i) => i.id), names);
          }}
          onClose={() => setRenameMany(undefined)}
        />
      )}
      {palette && <Palette commands={commands()} onClose={() => setPalette(false)} />}
      {peeking && viewed && <QuickLook ipc={ipc} theme={theme} one={viewed} onClose={() => setPeeking(false)} />}
      {blankMenu && !onMap && !searching && <BlankMenu at={blankMenu} ops={ops} types={types} hidden={prefs.menuHidden} onClose={closeBlankMenu} onWindows={() => {
          const session = rows.session;
          if (session !== undefined) shellCommand(session, [], ipc.showFolderMenu(session));
        }} />}
      <SettingsPanel ipc={ipc} explorer={explorer} prefs={prefs} onPrefs={changePrefs} open={settingsOpen} userCommands={userCommands} onUserCommands={setUserCommands} currentFolder={path} onClose={() => setSettingsOpen(false)} onTheme={setTheme} />
      {shelf.length > 0 && (
        <Shelf
          paths={shelf}
          canDrop={!atHome && !searching && listing.session !== undefined}
          onDrop={dropShelf}
          onRemove={(gone) => changeShelf(shelf.filter((p) => p !== gone))}
          onClear={() => changeShelf([])}
        />
      )}
      <footer>
        {/* Số kết quả đã có ở dòng trạng thái của tìm kiếm, Bản đồ cũng có dòng trạng thái riêng. */}
        {searching ? "Tìm kiếm" : !onMap && !atHome && `${listing.total.toLocaleString("vi-VN")} mục${listing.done || listing.error ? "" : ", đang đọc..."}`}
        {!onMap && selected.size > 0 && (
          <span>
            {" "}
            · đã chọn {selected.size.toLocaleString("vi-VN")}
            {chosenSize !== null && ` · ${formatSize(chosenSize)}`}
          </span>
        )}
        <span role="status"> {problem || (dualShown && sideStatus) || ops.status?.message}</span>
        {gitShown && <span className="mute"> · Git: {gitShown.branch}</span>}
        {queued > 0 && <QueueStatus ipc={ipc} />}
        {ops.busy && <ZipProgress ipc={ipc} />}
        {ops.status?.undoable && (
          <button type="button" className="undo" onClick={ops.undo}>
            Hoàn tác
          </button>
        )}
      </footer>
    </div>
  );
}
