import { createRoot } from "react-dom/client";
import { App } from "./App";
import { tauriIpc } from "./ipc";
import { load, type Saved } from "./tabs/saved";

/** Tabs from the previous session, dropping folders that no longer exist. */
async function previous(): Promise<Saved | undefined> {
  const saved = load();
  if (!saved) return;
  const gone = new Set(await tauriIpc.missingDirs(saved.tabs.map((t) => t.path)).catch(() => []));
  const tabs = saved.tabs.filter((t) => !gone.has(t.path));
  if (!tabs.length) return;
  return { tabs, active: Math.max(0, tabs.indexOf(saved.tabs[saved.active])) };
}

void tauriIpc.initialPath().then(async ({ path, explicit }) => {
  // Windows opened with `--open` neither read nor write the tab list.
  const saved = explicit ? undefined : await previous();
  createRoot(document.getElementById("root")!).render(<App ipc={tauriIpc} initialPath={path} saved={saved} keepTabs={!explicit} />);
});
