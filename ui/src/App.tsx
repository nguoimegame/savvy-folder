import { useEffect, useRef } from "react";
import "./app.css";
import { t } from "./i18n";
import { barEntries, barMenus } from "./app/commands";
import { Dialogs } from "./app/Dialogs";
import { MainPane } from "./app/MainPane";
import { Menus } from "./app/Menus";
import { StatusBar } from "./app/StatusBar";
import { type AppApi, type AppProps, useApp } from "./app/useApp";
import { useShortcuts } from "./app/useShortcuts";
import { play, ripple } from "./decor/motion";
import { Details } from "./details/Details";
import { QuickLook } from "./details/QuickLook";
import type { View } from "./ipc";
import { useWindowEvent } from "./lib/hooks";
import { Column } from "./listing/Column";
import { SidePane } from "./listing/SidePane";
import { joinPath, nameOf, parentOf, WEBSITES } from "./nav/path";
import { Sidebar } from "./nav/Sidebar";
import { TopBar } from "./nav/TopBar";
import { closeWebsite } from "./nav/WebPage";
import { CommandBar } from "./ops/CommandBar";
import { Shelf } from "./ops/Shelf";
import { DefaultPrompt } from "./settings/DefaultPrompt";
import { UpdatePrompt } from "./settings/UpdatePrompt";
import { SettingsPanel } from "./settings/SettingsPanel";
import { TabStrip } from "./tabs/TabStrip";

/** Window layout. State and actions live in `useApp`, keys in `useShortcuts`, commands in
    `commands`. */
export function App(props: AppProps) {
  const app = useApp(props);
  useShortcuts(app);
  useWindowEvent("pointerdown", ripple);
  const { ipc, prefs, changePrefs, settingsOpen, setSettingsOpen, theme, explorer, actions, shelf, selection } = app;
  const { path, listing, scroller, atHome, searching } = explorer;

  // A website stays alive while any tab can still return to it: leaving must not stop an upload.
  const open = WEBSITES.filter((w) => explorer.tabs.tabs.some(({ history: h }) => [...h.back, h.now, ...h.forward].some((p) => p.path === w.path))).map((w) => w.site).join();
  const wasOpen = useRef("");
  useEffect(() => {
    for (const { site } of WEBSITES) if (wasOpen.current.includes(site) && !open.includes(site)) closeWebsite(ipc, site);
    wasOpen.current = open;
  }, [ipc, open]);

  // Changing folders fades the list in; refreshing the same folder keeps it still.
  const shownPath = useRef(path);
  useEffect(() => {
    if (listing.session === undefined || shownPath.current === path) return;
    shownPath.current = path;
    play(scroller.current, [{ opacity: 0, transform: "translateY(8px)" }, { opacity: 1, transform: "none" }], { duration: 200 });
  }, [listing.session]);

  return (
    <div
      className="app"
      // WebView2's default context menu has "Reload", which is unusable here.
      onContextMenu={(e) => !(e.target as HTMLElement).closest("input, textarea") && e.preventDefault()}
    >
      <Bars app={app} />
      <Panes app={app} />
      <Menus app={app} />
      <Dialogs app={app} />
      {selection.peeking && selection.viewed && <QuickLook ipc={ipc} theme={theme} one={selection.viewed} onClose={() => selection.setPeeking(false)} />}
      <SettingsPanel
        ipc={ipc}
        explorer={app.defaultExplorer}
        prefs={prefs}
        onPrefs={changePrefs}
        open={settingsOpen}
        userCommands={actions.userCommands}
        onUserCommands={actions.setUserCommands}
        onRules={app.rules.changed}
        currentFolder={path}
        onClose={() => setSettingsOpen(false)}
        onTheme={app.setTheme}
      />
      {shelf.paths.length > 0 && (
        <Shelf
          paths={shelf.paths}
          canDrop={!atHome && !searching && listing.session !== undefined}
          onDrop={shelf.drop}
          onRemove={shelf.remove}
          onClear={shelf.clear}
        />
      )}
      <StatusBar app={app} />
    </div>
  );
}

/** Tab strip, address bar, and command bar. */
function Bars({ app }: { app: AppApi }) {
  const { ipc, results, setSettingsOpen, explorer, actions } = app;
  const { tabs, history, path, view, setView, searching, query, found, onMap, mode, mapFilter, setMapFilter, requests, newWindow } = explorer;
  return (
    <>
      <TabStrip
        art={app.theme?.id}
        ipc={ipc}
        tabs={tabs.tabs}
        active={tabs.active}
        onPick={explorer.switchTo}
        onClose={explorer.closeTab}
        onNew={() => explorer.newTab(path)}
        onMove={tabs.move}
        onTear={(tab) => {
          // With only one tab, this window is already that tab's window.
          if (tabs.tabs.length < 2) return;
          newWindow(tab.history.now.path);
          explorer.closeTab(tab, true);
        }}
        onError={explorer.failed}
      />
      <TopBar
        path={path}
        backList={history.backList}
        forwardList={history.forwardList}
        filter={onMap ? mapFilter : view.filter}
        showHidden={view.showHidden}
        mode={searching ? undefined : mode}
        editRequest={requests.address}
        filterRequest={requests.filter}
        onBack={explorer.back}
        onForward={explorer.forward}
        onJump={explorer.jumpTo}
        suggest={(text) => ipc.suggest(text, view.showHidden)}
        subfolders={(folder) => ipc.subfolders(folder, view.showHidden)}
        onTyped={explorer.goTyped}
        onUp={explorer.up}
        onGo={explorer.go}
        onNewTab={explorer.tabFor}
        search={
          searching
            ? {
                query,
                error: found.queryError,
                focusRequest: requests.search,
                onQuery: (query) => history.update({ query }),
                onDown: results.enter,
                onClose: explorer.closeSearch,
              }
            : undefined
        }
        onSearch={explorer.search}
        onFilter={(filter) => (onMap ? setMapFilter(filter) : setView((v) => ({ ...v, filter })))}
        onToggleHidden={explorer.toggleHidden}
        onReload={explorer.reload}
        onSettings={() => setSettingsOpen((v) => !v)}
        onMode={explorer.show}
      />
      <DefaultPrompt explorer={app.defaultExplorer} />
      <UpdatePrompt ipc={ipc} on={!!app.prefs.updates} onUpdating={explorer.handover} />
      {!explorer.atHome && <CommandBar ops={actions.ops} types={actions.newTypes} actions={barEntries(app)} onRename={actions.startRename} menus={barMenus(app)} />}
    </>
  );
}

/** Sidebar, main pane, and auxiliary panes opened alongside it. */
function Panes({ app }: { app: AppApi }) {
  const { ipc, prefs, changePrefs, theme, dual, labels, selection, dialogs, explorer, actions } = app;
  const { path, atHome, onMap, searching, view, rows, go, tabFor, newWindow, setProblem } = explorer;
  const { one, viewed } = selection;
  const miller = !!prefs.miller && !atHome && !onMap && !searching && !dual.shown;
  const above = miller ? parentOf(path) : undefined;
  const columnView: View = { key: "name", desc: false, filter: "", showHidden: view.showHidden, showSystem: prefs.showSystem };
  const column = { ipc, view: columnView, onGo: go, onOpen: actions.openFile };
  return (
    <main
      className={dual.shown ? "dual" : miller ? "miller" : undefined}
      onPointerDownCapture={(e) => dual.focus(!!(e.target as HTMLElement).closest(".side-pane"))}
    >
      <Sidebar ipc={ipc} path={path} showHidden={view.showHidden} pins={actions.pins} onGo={go} onNewTab={tabFor} onNewWindow={newWindow} onPinned={actions.pinned} onFreeSpace={(drive) => app.dialogs.ask("freeSpace", { path: drive })} onApps={() => app.dialogs.ask("apps", true)} onPerformance={() => app.dialogs.ask("performance", true)} onError={setProblem} />
      {above && <Column {...column} path={above} pane={2} current={nameOf(path)} label={t("Cột thư mục cha")} />}
      <MainPane app={app} />
      {dual.shown && (
        <SidePane
          ipc={ipc}
          start={dual.shown.start}
          active={dual.shown.active}
          showHidden={view.showHidden}
          showSystem={prefs.showSystem}
          hideExt={prefs.hideExt}
          folderSizes={prefs.folderSizes}
          handle={dual.pane}
          onSend={(from, ids, move) => dual.transfer(from, ids, rows.session, move)}
          onError={setProblem}
          onStatus={dual.setStatus}
          onPassword={(retry) => dialogs.ask("password", { retry })}
        />
      )}
      {miller && one?.kind === "folder" && <Column {...column} path={joinPath(path, one.name)} pane={3} label={t("Cột bên trong mục đang chọn")} />}
      {!atHome && !dual.shown && prefs.details && (
        <Details
          width={prefs.detailsWidth}
          onResize={(detailsWidth) => changePrefs({ detailsWidth })}
          ipc={ipc}
          theme={theme}
          one={viewed}
          count={explorer.selected.size}
          space={explorer.spaceRow}
          map={onMap}
          filtered={!!explorer.mapFilter.trim()}
          label={viewed && labels.of(viewed.row)}
          onLabel={viewed && !onMap ? labels.set : undefined}
        />
      )}
    </main>
  );
}
