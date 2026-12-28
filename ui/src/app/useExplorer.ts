import { useCallback, useEffect, useRef, useState } from "react";
import type { Ipc, Row, SfeError, SpaceRow, View } from "../ipc";
import { useLatest } from "../lib/hooks";
import type { Layout } from "../listing/layouts";
import { type ListingApi, useListing } from "../listing/useListing";
import type { Point } from "../menu/Menu";
import { crumbs, HOME, parentOf, samePath } from "../nav/path";
import type { Mode } from "../nav/TopBar";
import { remember as rememberTyped } from "../nav/typed";
import { useSearch } from "../search/useSearch";
import { DEFAULT_VIEW, type FolderView, folderView, rememberView } from "../settings/folderViews";
import { type Saved, save } from "../tabs/saved";
import { type Kept, type Tab, useTabs } from "../tabs/useTabs";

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

/** Phiên đóng trong lúc hỏi thì câu trả lời không còn cần nữa. */
const ignore = () => {};

/** Chỗ đang đứng trong Danh sách. */
interface Left {
  session?: number;
  ids: number[];
  top: number;
}

export interface ExplorerOptions {
  ipc: Ipc;
  initialPath: string;
  saved?: Saved;
  /** Nhớ các tab cho lần mở sau. */
  keepTabs?: boolean;
  showSystem: boolean;
}

/** Chỗ đang đứng: tab, đường dẫn, cách xem, lựa chọn, và việc đi lại giữa chúng. Mọi thứ ở đây đổi
    cùng nhau: đi chỗ khác hay đọc lại đều phải trả đúng lựa chọn và chỗ cuộn, nên không tách nhỏ hơn. */
export function useExplorer({ ipc, initialPath, saved, keepTabs, showSystem }: ExplorerOptions) {
  const tabs = useTabs(initialPath, saved);
  const { history } = tabs;
  const { path } = history;
  const searching = !!history.search;
  const query = history.search?.query ?? "";
  const [view, setView] = useState<View>(() => {
    const { key, desc, filter, showHidden, group } = tabs.kept;
    const saved = folderView(path);
    return { key: saved?.key ?? key, desc: saved?.desc ?? desc, filter, showHidden, group: saved ? saved.group : group };
  });
  const [selected, setSelected] = useState(new Set<number>());
  const [reveal, setReveal] = useState<{ at: number; version: number }>();
  const scroller = useRef<HTMLDivElement>(null);
  // Danh sách vẫn mở trong lúc tìm, để đóng tìm kiếm là thấy ngay.
  // Home, Mạng và Thùng rác là trang ảo: không có danh sách, thanh lệnh hay cột chi tiết.
  const atHome = path.startsWith("sfe:");
  const listing = useListing(ipc, atHome ? undefined : path, { ...view, showSystem });
  const found = useSearch(ipc, searching ? path : undefined, { query, key: view.key, desc: view.desc, showHidden: view.showHidden });
  const rows: ListingApi = searching ? found : listing;

  /** `id` của mục duy nhất đang chọn. */
  const only = selected.size === 1 ? [...selected][0] : undefined;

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
  /** Tăng lên là con trỏ cần nhảy vào chỗ đó. */
  const [requests, setRequests] = useState({ address: 0, filter: 0, search: 0, map: 0 });
  const request = (what: keyof typeof requests) => setRequests((r) => ({ ...r, [what]: r[what] + 1 }));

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
  /** Phiên của bảng và của Danh sách ở lần vẽ mới nhất, để bỏ câu trả lời về muộn. */
  const current = useLatest(rows.session);
  const listed = useLatest(listing.session);
  const restore = useRef<Restore>(undefined);
  /** Phiên của Danh sách mà một lệnh trong menu của kết quả tìm kiếm có thể đã làm cũ. */
  const outdated = useRef<number>(undefined);

  /** Rời thư mục đang xem: ô lọc chỉ có nghĩa cho thư mục đó. */
  const leave = () => {
    setProblem("");
    setRequests((r) => ({ ...r, search: 0 })); // Quay lại tìm kiếm thì con trỏ không nhảy vào ô tìm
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
    request("search");
    if (searching) return;
    if (!onMap) remember();
    setSpaceRow(undefined);
    history.update({ query: "" });
  };
  const show = (next: Mode) => {
    if (next === "map") request("map");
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
  const latestGo = useLatest(go);
  const activeTab = useLatest(tabs.active);

  const jumpTo = (by: number) => {
    leave();
    history.jump(by);
  };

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
    switchTo(tabFor(at));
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
    return tabs.add(at, { key, desc, showHidden, layout });
  };
  const newWindow = (at: string) => {
    setProblem("");
    ipc.newWindow(at).catch(failed);
  };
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
  /** Đọc lại rồi chọn các mục có tên `names`; `edit` thì mở luôn ô đổi tên. */
  const rereadTo = (names: string[], change: Partial<Restore> = {}) => {
    restore.current = { path, session: listing.session, names, ...change };
    listing.reload();
  };
  /** Đọc lại, giữ lựa chọn và chỗ cuộn. */
  const rereadHere = () => reread([...selected], scroller.current?.scrollTop ?? 0);
  /** Danh sách phía sau tìm kiếm hay Bản đồ có thể đã cũ: về là đọc lại. */
  const markOutdated = () => void (outdated.current = listing.session);
  /** Chỗ cuộn của phiên `session`. Đã sang Bản đồ thì không còn bảng: lấy vị trí nhớ lúc rời đi. */
  const topOf = (session: number) => scroller.current?.scrollTop ?? (left.current.session === session ? left.current.top : 0);
  /** Trả con trỏ cho bảng. */
  const focusGrid = () => scroller.current?.closest<HTMLElement>("[role=grid]")?.focus();
  const closeActiveTab = () => closeTab(tabs.tabs.find((t) => t.id === tabs.active)!);
  const toggleHidden = () => setView((v) => ({ ...v, showHidden: !v.showHidden }));

  return {
    tabs, history, path, searching, query, atHome, onMap, mode, setMode,
    view, setView, choose, layout, toggleHidden,
    selected, setSelected, only, editing, setEditing, reveal, setReveal, scroller, focusGrid,
    listing, found, rows, current, deferred,
    blankMenu, setBlankMenu, closeBlankMenu, itemMenu, setItemMenu,
    problem, setProblem, failed, requests, request,
    homeReload, mapReload, mapFilter, setMapFilter, spaceRow, setSpaceRow, spaceSession, setSpaceSession,
    reload, rereadTo, rereadHere, markOutdated, topOf,
    search, closeSearch, show, go, up, back, forward, jumpTo, goTyped, openContaining, revealIn,
    switchTo, newTab, tabFor, reopenTab, canReopen: () => shut.current.length > 0, closeTab, closeActiveTab, stepTab, newWindow,
  };
}
export type Explorer = ReturnType<typeof useExplorer>;
