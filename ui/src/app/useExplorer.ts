import { useCallback, useEffect, useRef, useState } from "react";
import type { Ipc, Row, SfeError, SpaceRow, View } from "../ipc";
import { useLatest } from "../lib/hooks";
import type { Layout } from "../listing/layouts";
import { type ListingApi, useListing } from "../listing/useListing";
import type { Point } from "../menu/Menu";
import { crumbs, HOME, parentOf, samePath } from "../nav/path";
import type { Mode } from "../nav/TopBar";
import { remember as rememberTyped } from "../nav/typed";
import { rememberVisit } from "../nav/visited";
import { useSearch } from "../search/useSearch";
import { DEFAULT_VIEW, type FolderView, folderView, rememberView } from "../settings/folderViews";
import { joined, load, save, type Saved } from "../tabs/saved";
import { type Kept, type Tab, useTabs } from "../tabs/useTabs";

/** Action to replay once folder `path` finishes loading in a new session. */
interface Restore {
  path: string;
  session?: number;
  names: string[];
  /** Scroll position to preserve; if unset, scroll to the selected item. */
  top?: number;
  /** Enter rename mode on the first item, after creating a new one. */
  edit?: boolean;
}

/** If the session closes while querying, the response is no longer needed. */
const ignore = () => {};

/** Current position in List view. */
interface Left {
  session?: number;
  ids: number[];
  top: number;
}

interface ExplorerOptions {
  ipc: Ipc;
  initialPath: string;
  saved?: Saved;
  /** Persist tabs for the next launch. */
  keepTabs?: boolean;
  showSystem: boolean;
}

/** Current location: tabs, path, view mode, selection, and navigation between them. Everything
    here changes together: navigating or refreshing must restore exact selection and scroll
    position, so it is not split further. */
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
  // List view stays open during search so closing search shows it immediately.
  // Home, Network, and Recycle Bin are virtual pages: no listing, command bar, or details pane.
  const atHome = path.startsWith("sfe:");
  const listing = useListing(ipc, atHome ? undefined : path, { ...view, showSystem });
  // Only folders that were read successfully; a failed one never finishes.
  useEffect(() => {
    if (!atHome && listing.done && listing.session !== undefined) rememberVisit(path);
  }, [listing.session, listing.done]);
  const found = useSearch(ipc, searching ? path : undefined, { query, key: view.key, desc: view.desc, showHidden: view.showHidden });
  const rows: ListingApi = searching ? found : listing;

  /** `id` of the single selected item. */
  const only = selected.size === 1 ? [...selected][0] : undefined;

  /** Session, selection, and scroll position of List view when switching to Space map or search. */
  const left = useRef<Left>({ ids: [], top: 0 });
  /** List view position to restore when closing search without refreshing. */
  const stay = useRef<Left>(undefined);

  // id is only meaningful within a single session.
  useEffect(() => {
    const kept = stay.current?.session === rows.session ? stay.current : undefined;
    stay.current = undefined;
    setSelected(new Set(kept?.ids));
    setReveal(undefined);
    setEditing(undefined);
    deferred.current = undefined; // the new session already refreshed
    if (kept && scroller.current) scroller.current.scrollTop = kept.top;
  }, [rows.session]);

  /** Refresh deferred while the user is typing a name: refreshing immediately would drop the rename
      input. */
  const deferred = useRef<() => void>(undefined);
  /** `id` of the item being renamed inline. */
  const [editing, setEditing] = useState<number>();
  const [blankMenu, setBlankMenu] = useState<Point>();
  /** Menu for items `ids`; valid only while the table is still on `session`. */
  const [itemMenu, setItemMenu] = useState<{ session: number; ids: number[]; at: Point }>();
  const closeBlankMenu = useCallback(() => setBlankMenu(undefined), []);
  /** Incrementing this signals that focus should move there. */
  const [requests, setRequests] = useState({ address: 0, filter: 0, search: 0, map: 0 });
  const request = (what: keyof typeof requests) => setRequests((r) => ({ ...r, [what]: r[what] + 1 }));

  const [problem, setProblem] = useState("");
  const [homeReload, setHomeReload] = useState(0);

  // Only Space map scans, so the app always opens in List view and does not remember the view.
  const [mode, setMode] = useState<Mode>("list");
  const [layout, setLayout] = useState<Layout>(() => folderView(path)?.layout ?? tabs.kept.layout);
  // Moving to another folder in the same tab uses its saved view; tab switches are handled by
  // `switchTo`.
  const [shownAt, setShownAt] = useState({ tab: tabs.active, path });
  if (shownAt.tab !== tabs.active || shownAt.path !== path) {
    setShownAt({ tab: tabs.active, path });
    if (shownAt.tab === tabs.active) {
      const to = folderView(path) ?? DEFAULT_VIEW;
      setLayout(to.layout);
      setView((v) => ({ ...v, key: to.key, desc: to.desc, group: to.group }));
    }
  }
  /** User changes the view: apply and remember it for this folder. */
  const choose = (change: Partial<FolderView>) => {
    const next: FolderView = { layout, key: view.key, desc: view.desc, group: view.group, ...change };
    setLayout(next.layout);
    setView((v) => ({ ...v, key: next.key, desc: next.desc, group: next.group }));
    if (!history.search) rememberView(path, next);
  };
  // Search overlays the active view: Space map must close so two screens do not hold a tree at once.
  const onMap = mode === "map" && !searching && !atHome;
  // One filter per view: Space map syntax is not a name filter.
  const [mapFilter, setMapFilter] = useState("");
  const [spaceRow, setSpaceRow] = useState<SpaceRow>();
  /** Space map session for the selected tile; absent when that tile does not accept commands. */
  const [spaceSession, setSpaceSession] = useState<number>();
  const [mapReload, setMapReload] = useState(0);
  /** Table and List view sessions from the latest render, to discard stale responses. */
  const current = useLatest(rows.session);
  const listed = useLatest(listing.session);
  const restore = useRef<Restore>(undefined);
  /** List view session that a search-results context menu command may have made stale. */
  const outdated = useRef<number>(undefined);

  /** Leaving the current folder: the filter box only applies to that folder. */
  const leave = () => {
    setProblem("");
    setRequests((r) => ({ ...r, search: 0 })); // Returning to search does not move focus into the search box
    if (searching) history.update({ query, top: scroller.current?.scrollTop, id: only, tree: found.opened?.tree });
    // List view had not restored its old position before Space map changed folders: it is now invalid.
    if (onMap) restore.current = undefined;
    setView((v) => (v.filter ? { ...v, filter: "" } : v));
    setMapFilter("");
    setSpaceRow(undefined);
  };
  /** Refresh the current folder while keeping items `ids` selected and scroll at `top`. */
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
  // The table unmounts when switching views, so save the current position beforehand.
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
    // A Windows menu action in Space map or search results may have deleted or renamed files, so
    // refresh on return.
    const changed = mode === "map" || (outdated.current !== undefined && outdated.current === session);
    outdated.current = undefined;
    const pending = restore.current;
    if (pending?.path === path) {
      // The previous refresh did not finish restoring the old position: let this one restore it.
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
  /** Open the Space map of another folder. */
  const goMap = (next: string) => {
    go(next);
    setMode("map");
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

  /** Navigate to text entered in the address bar. */
  const goTyped = (text: string) => {
    setProblem("");
    if (text.toLowerCase() === "home") return go(HOME);
    const arrive = (path: string) => {
      latestGo.current(path);
      // Non-existent locations are not worth remembering.
      void ipc.missingDirs([path]).then((missing) => missing.length || rememberTyped(text), ignore);
    };
    // Regular paths navigate directly without asking Windows.
    if (!text.includes("%") && !/^shell:/i.test(text)) return arrive(text);
    const tab = tabs.active;
    ipc.resolveAddress(text).then((path) => activeTab.current === tab && arrive(path), failed);
  };
  // The response arrives after another render, so read the latest tab and `go`.
  const latestGo = useLatest(go);
  const activeTab = useLatest(tabs.active);

  const jumpTo = (by: number) => {
    leave();
    history.jump(by);
  };

  // Refreshing after a menu command must not lose the user's position.
  useEffect(() => {
    const kept = restore.current;
    const session = listing.session;
    // Space map and search have no table to restore scroll position; `show` handles it on return.
    if (mode !== "list" || searching || !kept || !listing.done || session === undefined || session === kept.session) return;
    restore.current = undefined;
    if (kept.path !== path) return;
    if (scroller.current && kept.top !== undefined) scroller.current.scrollTop = kept.top;
    if (!kept.names.length) return;
    // id changes after refresh, so reselect by name.
    const { version } = listing;
    // Items that are hidden or filtered out (e.g., going up from a hidden folder) must not be selected.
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

  // Returning to a search: restore position if it is still the same session so `id` remains valid.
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

  // Deselect any item hidden by the filter or hidden-files setting.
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

  /** Latest tab switch; earlier ones still waiting for names are discarded. */
  const switching = useRef(0);
  /** Closed tabs, so a pending switch waiting for names does not return to them. */
  const closed = useRef(new Set<number>());
  /** Switch to another tab; `drop` is the tab to close after leaving it. */
  const switchTo = (target: Tab, drop?: number) => {
    const turn = ++switching.current;
    if (target.id === tabs.active) return;
    const session = listing.session;
    const ids = !searching && !onMap ? [...selected] : [];
    const swap = (names: string[]) => {
      // The target tab may have been closed while querying names.
      if (switching.current !== turn || closed.current.has(target.id)) return;
      const { key, desc, showHidden, filter } = view;
      // Before loading completes, this tab's selection and scroll position live in the pending restore.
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
      // Nothing from the old tab may receive commands in the new tab.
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
      // Same path does not automatically reopen the listing.
      if (next.path === path) listing.reload();
    };
    if (session === undefined || !ids.length) return swap([]);
    void ipc.namesOf(session, ids).then(swap, () => swap([]));
  };
  const newTab = (at: string) => {
    switchTo(tabFor(at));
  };
  /** Closed tabs, most recent last, for reopening. */
  const shut = useRef<{ path: string; kept: Partial<Kept> }[]>([]);
  const reopenTab = () => {
    const last = shut.current.pop();
    if (last) switchTo(tabs.add(last.path, last.kept));
  };
  /** `torn`: tab moved to a new window, not counted as closed. */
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
  /** Add a tab without switching to it. */
  const tabFor = (at: string) => {
    const { key, desc, showHidden } = view;
    return tabs.add(at, { key, desc, showHidden, layout });
  };
  const newWindow = (at: string) => {
    setProblem("");
    ipc.newWindow(at).catch(failed);
  };
  /** Tab list from before an update started. The app reopens without arguments, so a window that
      normally keeps no tabs saves them too, after the ones already there. */
  const before = useRef<Saved>(undefined);
  const [updating, setUpdating] = useState(false);
  const handover = (on: boolean) => {
    if (keepTabs) return;
    if (on) before.current = load();
    else save(before.current);
    setUpdating(on);
  };
  useEffect(() => {
    if (!keepTabs && !updating) return;
    const now: Saved = {
      active: tabs.tabs.findIndex((t) => t.id === tabs.active),
      tabs: tabs.tabs.map((t) => {
        const { key, desc, showHidden } = t.id === tabs.active ? view : t.kept;
        return { path: t.history.now.path, key, desc, showHidden, layout: t.id === tabs.active ? layout : t.kept.layout };
      }),
    };
    save(keepTabs ? now : joined(before.current, now));
  }, [keepTabs, updating, tabs.tabs, tabs.active, view.key, view.desc, view.showHidden, layout]);

  /** Open a result's containing folder and preselect it. */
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
      // The searched folder's own listing is still open and must refresh before selecting.
      if (parent === path) listing.reload();
    }, failed);
  };
  /** Navigate to `folder` and preselect `name`. */
  const revealIn = (folder: string, name: string) => {
    restore.current = { path: folder, names: [name] };
    setMode("list");
    leave();
    history.push(folder);
  };
  /** Refresh and select items named `names`; if `edit` is set, also open the rename input. */
  const rereadTo = (names: string[], change: Partial<Restore> = {}) => {
    restore.current = { path, session: listing.session, names, ...change };
    listing.reload();
  };
  /** Refresh, preserving selection and scroll position. */
  const rereadHere = () => reread([...selected], scroller.current?.scrollTop ?? 0);
  /** The List view behind search or Space map may be stale: refresh on return. */
  const markOutdated = () => void (outdated.current = listing.session);
  /** Scroll position for `session`. In Space map there is no table: use the saved position from
      when we left. */
  const topOf = (session: number) => scroller.current?.scrollTop ?? (left.current.session === session ? left.current.top : 0);
  /** Return focus to the table. */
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
    search, closeSearch, show, go, goMap, up, back, forward, jumpTo, goTyped, openContaining, revealIn,
    switchTo, newTab, tabFor, reopenTab, canReopen: () => shut.current.length > 0, closeTab, closeActiveTab, stepTab, newWindow, handover,
  };
}
export type Explorer = ReturnType<typeof useExplorer>;
