import { createRoot } from "react-dom/client";
import { App } from "./App";
import { tauriIpc } from "./ipc";
import { load, type Saved } from "./tabs/saved";

/** Tab của lần trước, bỏ những thư mục không còn. */
async function previous(): Promise<Saved | undefined> {
  const saved = load();
  if (!saved) return;
  const gone = new Set(await tauriIpc.missingDirs(saved.tabs.map((t) => t.path)).catch(() => []));
  const tabs = saved.tabs.filter((t) => !gone.has(t.path));
  if (!tabs.length) return;
  return { tabs, active: Math.max(0, tabs.indexOf(saved.tabs[saved.active])) };
}

void tauriIpc.initialPath().then(async ({ path, explicit }) => {
  // Cửa sổ mở bằng `--open` không đọc cũng không ghi danh sách tab.
  const saved = explicit ? undefined : await previous();
  createRoot(document.getElementById("root")!).render(<App ipc={tauriIpc} initialPath={path} saved={saved} keepTabs={!explicit} />);
});
