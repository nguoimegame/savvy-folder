/** UI-only display preferences, persisted across sessions. */
import { readStored, writeStored } from "../lib/store";
import { type Column, readColumns } from "../listing/columns";
import { type MenuCommand, readHidden } from "../menu/commands";

const KEY = "sfe.prefs";

export interface Prefs {
  hideExt: boolean;
  showSystem: boolean;
  checkboxes: boolean;
  /** Compute and display folder sizes in the list. */
  folderSizes?: boolean;
  /** User-rebound keyboard shortcuts, keyed by command ID. */
  keys?: Partial<Record<string, string>>;
  /** Git status dots in the list. */
  git?: boolean;
  /** Column view mode. */
  miller?: boolean;
  /** Ask savvyfolder.com daily for a new version. On unless turned off; the only request the app makes by itself. */
  updates?: boolean;
  /** Show the details pane. */
  details: boolean;
  detailsWidth: number;
  columns: Column[];
  /** Commands hidden from the context menu. */
  menuHidden: MenuCommand[];
}

export function loadPrefs(): Prefs {
  const read = (readStored(KEY) ?? {}) as Partial<Prefs>;
  return {
    hideExt: read.hideExt === true,
    showSystem: read.showSystem === true,
    checkboxes: read.checkboxes === true,
    folderSizes: read.folderSizes === true,
    git: read.git === true,
    miller: read.miller === true,
    updates: read.updates !== false,
    keys: Object.fromEntries(Object.entries(read.keys ?? {}).filter(([, key]) => typeof key === "string")),
    columns: readColumns(read.columns),
    menuHidden: readHidden(read.menuHidden),
    details: read.details !== false,
    detailsWidth: typeof read.detailsWidth === "number" && read.detailsWidth >= 220 && read.detailsWidth <= 720 ? read.detailsWidth : 300,
  };
}

export const savePrefs = (prefs: Prefs) => writeStored(KEY, prefs);
