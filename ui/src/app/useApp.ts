import { useEffect, useState } from "react";
import type { Ipc, Theme } from "../ipc";
import { loadPrefs, type Prefs, savePrefs } from "../settings/prefs";
import { useDefaultExplorer } from "../settings/useDefaultExplorer";
import type { Saved } from "../tabs/saved";
import { useActions } from "./useActions";
import { useDialogs } from "./useDialogs";
import { useDualPane } from "./useDualPane";
import { useExplorer } from "./useExplorer";
import { useGitStatus } from "./useGitStatus";
import { useLabels } from "./useLabels";
import { useResults } from "./useResults";
import { useRuleHits } from "./useRuleHits";
import { useSelection } from "./useSelection";
import { useShelf } from "./useShelf";

export interface AppProps {
  ipc: Ipc;
  initialPath: string;
  saved?: Saved;
  /** Nhớ các tab cho lần mở sau. */
  keepTabs?: boolean;
}

/** Toàn bộ trạng thái và việc của app, ghép từ các hook theo việc. Màn hình, menu và phím tắt đều
    dùng chung một đối tượng này, nên một lệnh chỉ được viết một lần. */
export function useApp({ ipc, ...options }: AppProps) {
  const [prefs, setPrefs] = useState(loadPrefs);
  const changePrefs = (change: Partial<Prefs>) => {
    const next = { ...prefs, ...change };
    setPrefs(next);
    savePrefs(next);
  };
  const [theme, setTheme] = useState<Theme>();
  const [settingsOpen, setSettingsOpen] = useState(false);
  const defaultExplorer = useDefaultExplorer(ipc);

  const explorer = useExplorer({ ipc, ...options, showSystem: prefs.showSystem });
  const results = useResults(explorer);
  const selection = useSelection(ipc, explorer);
  const dialogs = useDialogs(explorer.rows.session, explorer.onMap);
  const actions = useActions(ipc, explorer, dialogs, selection.clipboardChanged);
  const dual = useDualPane(ipc, explorer);
  const labels = useLabels(ipc, explorer);
  const shelf = useShelf(ipc, explorer);
  const git = useGitStatus(ipc, explorer, !!prefs.git);
  const [ruleChanges, setRuleChanges] = useState(0);
  const { session } = explorer.rows;
  const rules = {
    hits: useRuleHits(ipc.rulesPreview, session, actions.ops.status, ruleChanges),
    habits: useRuleHits(ipc.ruleHabits, session, actions.ops.status, ruleChanges),
    changed: () => setRuleChanges((n) => n + 1),
  };

  const [downloads, setDownloads] = useState<string>();
  useEffect(() => {
    // Không biết Tải xuống ở đâu thì chỉ là không có nút Tổng kết; lệnh vẫn ở menu Kiểu xem.
    ipc.places().then((all) => setDownloads(all.folders.find((f) => f.kind === "downloads")?.path), () => {});
  }, [ipc]);
  const plain = (path: string) => path.replace(/\\+$/, "").toLowerCase();
  const inDownloads = !!downloads && plain(explorer.path) === plain(downloads);

  return { ipc, prefs, changePrefs, theme, setTheme, settingsOpen, setSettingsOpen, defaultExplorer, explorer, results, selection, dialogs, actions, dual, labels, shelf, git, rules, inDownloads };
}
export type AppApi = ReturnType<typeof useApp>;
