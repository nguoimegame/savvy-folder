import { Art } from "../decor/Art";
import { Home } from "../home/Home";
import { t, tm } from "../i18n";
import { Gallery } from "../nav/Gallery";
import { BIN, deviceOf, GALLERY, NET, parentOf, websiteOf } from "../nav/path";
import { RecycleBin } from "../nav/RecycleBin";
import { ShellBrowser } from "../nav/ShellBrowser";
import { WebPage } from "../nav/WebPage";
import { SpaceMap } from "../space/SpaceMap";
import { ListTable } from "./ListTable";
import { ResultsPane } from "./ResultsPane";
import type { AppApi } from "./useApp";

/** Main pane: a virtual page, Space map, search results, or the current folder listing. */
export function MainPane({ app }: { app: AppApi }) {
  const { ipc, explorer, actions, dialogs } = app;
  const { path, atHome, onMap, searching, listing, rows, view, homeReload, go, tabFor, revealIn, setProblem, setBlankMenu } = explorer;
  if (atHome) {
    const page = { ipc, reload: homeReload, onError: setProblem };
    const website = websiteOf(path);
    if (website) return <WebPage key={path} {...page} website={website} />;
    const device = deviceOf(path);
    if (path === NET || device) return <ShellBrowser key={path} {...page} device={device} onGo={go} onNewTab={tabFor} />;
    if (path === GALLERY) return <Gallery {...page} onReveal={revealIn} />;
    if (path === BIN) return <RecycleBin {...page} />;
    return (
      <Home
        {...page}
        pins={actions.pins}
        filterRequest={explorer.requests.filter}
        onGo={go}
        onNewTab={tabFor}
        onNewWindow={explorer.newWindow}
        onMap={explorer.goMap}
        onReveal={revealIn}
        onPinned={actions.pinned}
        onDuplicates={(folder) => dialogs.ask("duplicates", { path: folder })}
        onFreeSpace={(drive) => dialogs.ask("freeSpace", { path: drive })}
        onApps={() => dialogs.ask("apps", true)}
        onPerformance={() => dialogs.ask("performance", true)}
      />
    );
  }
  // Both Space map and the table listen for keys on `window`, so never mount them together.
  if (onMap) return <MapPane app={app} />;
  if (rows.error)
    return (
      <div className="state">
        <Art name="error" />
        <p>{tm(rows.error.message)}</p>
        <div className="actions">
          <button type="button" className="primary" onClick={rows.reload}>
            {t("Thử lại")}
          </button>
          {searching && parentOf(path) && (
            <button type="button" className="secondary" onClick={explorer.up}>
              {t("Lên thư mục cha")}
            </button>
          )}
        </div>
      </div>
    );
  if (searching) return <ResultsPane app={app} />;
  if (listing.done && listing.total === 0)
    return (
      <div
        className="state"
        onContextMenu={(e) => {
          e.preventDefault();
          setBlankMenu({ x: e.clientX, y: e.clientY });
        }}
      >
        <Art name={view.filter ? "nomatch" : "empty"} />
        <p>{view.filter ? t("Không có mục nào khớp “{0}”", view.filter) : t("Thư mục này đang trống")}</p>
      </div>
    );
  return <ListTable app={app} />;
}

function MapPane({ app: { ipc, theme, prefs, explorer, actions: { ops } } }: { app: AppApi }) {
  const { tabs, path, mapFilter, setMapFilter, mapReload, requests, go, setSpaceRow, setSpaceSession, setProblem } = explorer;
  return (
    <SpaceMap
      key={tabs.active}
      ipc={ipc}
      path={path}
      filter={mapFilter}
      theme={theme}
      reload={mapReload}
      focus={requests.map}
      menuHidden={prefs.menuHidden}
      onGo={go}
      onFilter={setMapFilter}
      onSelect={(row, session) => {
        setSpaceRow(row);
        setSpaceSession(session);
      }}
      onCommand={(outcome, tile) => {
        if (outcome === "delete") ops.removeTile(tile);
        else if (outcome === "cut" || outcome === "copy") ops.copyTile(tile, outcome === "cut");
        else if (outcome === "paste" || outcome === "rename") setProblem(t("Hãy dán và đổi tên ở Danh sách."));
      }}
      onProblem={setProblem}
    />
  );
}
