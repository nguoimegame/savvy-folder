import { Channel, invoke } from "@tauri-apps/api/core";

export type SortKey = "name" | "modified" | "size";
export interface View {
  key: SortKey;
  desc: boolean;
  filter: string;
  showHidden: boolean;
}
export interface Row {
  id: number;
  name: string;
  ext: string;
  kind: "folder" | "file";
  size: number | null;
  modifiedMs: number;
  cloudOnly: boolean;
}
export interface Page {
  version: number;
  total: number;
  rows: Row[];
}
export interface SfeError {
  code: string;
  message: string;
}
export interface Theme {
  id: string;
  name: string;
  appearance: "light" | "dark";
  tokens: Record<string, string>;
}
export interface ThemeList {
  selected: string;
  themes: Theme[];
  problems: { file: string; issues: { path: string; message: string }[] }[];
}
export type ListEvent =
  | { type: "progress" | "done"; version: number; total: number }
  | { type: "failed"; error: SfeError };

export interface Ipc {
  initialPath(): Promise<string>;
  openDir(path: string, view: View, onEvent: (e: ListEvent) => void): Promise<number>;
  rows(session: number, start: number, len: number): Promise<Page>;
  setView(session: number, view: View): Promise<number>;
  rowPath(session: number, id: number): Promise<string>;
  showContextMenu(session: number, ids: number[]): Promise<"invoked" | "cancelled">;
  startDrag(session: number, ids: number[]): Promise<"dropped" | "cancelled">;
  closeDir(session: number): Promise<void>;
  themes(): Promise<ThemeList>;
  setTheme(id: string): Promise<void>;
}

export const tauriIpc: Ipc = {
  initialPath: () => invoke("initial_path"),
  openDir(path, view, onEvent) {
    const channel = new Channel<ListEvent>();
    channel.onmessage = onEvent;
    return invoke("open_dir", { path, view, onEvent: channel });
  },
  rows: (session, start, len) => invoke("rows", { session, start, len }),
  setView: (session, view) => invoke("set_view", { session, view }),
  rowPath: (session, id) => invoke("row_path", { session, id }),
  showContextMenu: (session, ids) => invoke("show_context_menu", { session, ids }),
  startDrag: (session, ids) => invoke("start_drag", { session, ids }),
  closeDir: (session) => invoke("close_dir", { session }),
  themes: () => invoke("themes"),
  setTheme: (id) => invoke("set_theme", { id }),
};
