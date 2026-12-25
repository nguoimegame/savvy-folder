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
  /** Thư mục chứa, tính từ thư mục đang tìm. Chỉ có trong kết quả tìm kiếm. */
  folder?: string | null;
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
export interface Manifest {
  api: number;
  id: string;
  name: string;
  version: string;
  entry: string;
  extensions: string[];
  maxBytes: number;
}
export interface AiView {
  enabled: boolean;
  roots: string[];
  /** Đường dẫn của sfe.exe để chép vào cấu hình MCP. */
  mcpCommand: string;
  /** Bản settings.json hỏng đã được giữ lại, nếu có. */
  broken?: string | null;
}
export interface Drive {
  path: string;
  /** `null` khi không hỏi được, ví dụ ổ mạng hay ổ đĩa quang. */
  free: number | null;
  total: number | null;
}
export interface Folder {
  kind: "downloads" | "documents" | "desktop" | "pictures" | "home";
  name: string;
  path: string;
}
export interface Places {
  folders: Folder[];
  drives: Drive[];
}
export type ListEvent =
  | { type: "progress" | "done"; version: number; total: number }
  | { type: "failed"; error: SfeError };

export interface SearchView {
  query: string;
  key: SortKey;
  desc: boolean;
  showHidden: boolean;
}
export interface SearchStatus {
  version: number;
  total: number;
  /** Số mục khớp đang bị ẩn. */
  hidden: number;
  /** Số mục đã đọc trong thư mục đang tìm. */
  read: number;
  unreadable: number;
  phase: "reading" | "done" | "stopped";
  /** Kết quả có thể đã cũ. */
  stale: boolean;
  finishedMs: number | null;
}
export type SearchEvent = ({ type: "status" } & SearchStatus) | { type: "failed"; error: SfeError };
export interface SearchOpened {
  session: number;
  /** Dùng lại dữ liệu đang có, nên `id` cũ vẫn đúng. */
  reused: boolean;
  /** Đã từng ngừng theo dõi, nên có thể sót thay đổi. */
  gap: boolean;
  /** Câu tìm viết sai nên được coi như trống. */
  error: SfeError | null;
}

export interface Ipc {
  initialPath(): Promise<string>;
  openDir(path: string, view: View, onEvent: (e: ListEvent) => void): Promise<number>;
  rows(session: number, start: number, len: number): Promise<Page>;
  setView(session: number, view: View): Promise<number>;
  rowPath(session: number, id: number): Promise<string>;
  showContextMenu(session: number, ids: number[]): Promise<"invoked" | "cancelled">;
  openItem(session: number, id: number): Promise<void>;
  findIds(session: number, names: string[]): Promise<number[]>;
  /** `id` ở các vị trí `start..=end` theo thứ tự đang hiện. */
  idsIn(session: number, start: number, end: number): Promise<number[]>;
  /** Những `id` không bị bộ lọc hay chế độ ẩn file che mất. */
  visibleIds(session: number, ids: number[]): Promise<number[]>;
  namesOf(session: number, ids: number[]): Promise<string[]>;
  places(): Promise<Places>;
  extensionProblems(): Promise<ThemeList["problems"]>;
  startDrag(session: number, ids: number[]): Promise<"dropped" | "cancelled">;
  closeDir(session: number): Promise<void>;
  /** Tìm trong `path` và mọi cấp bên dưới. Phiên trả về dùng được với `rows`, `openItem`… */
  searchOpen(path: string, force: boolean, view: SearchView, onEvent: (e: SearchEvent) => void): Promise<SearchOpened>;
  searchSetView(session: number, view: SearchView): Promise<number>;
  searchStop(session: number): Promise<void>;
  themes(): Promise<ThemeList>;
  viewerFor(ext: string): Promise<Manifest | null>;
  readRange(session: number, id: number, offset: number, len: number): Promise<ArrayBuffer>;
  setTheme(id: string): Promise<void>;
  aiSettings(): Promise<AiView>;
  setAiEnabled(enabled: boolean): Promise<AiView>;
  addAiRoot(path: string): Promise<AiView>;
  removeAiRoot(path: string): Promise<AiView>;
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
  openItem: (session, id) => invoke("open_item", { session, id }),
  findIds: (session, names) => invoke("find_ids", { session, names }),
  idsIn: (session, start, end) => invoke("ids_in", { session, start, end }),
  visibleIds: (session, ids) => invoke("visible_ids", { session, ids }),
  namesOf: (session, ids) => invoke("names_of", { session, ids }),
  places: () => invoke("places"),
  extensionProblems: () => invoke("extension_problems"),
  startDrag: (session, ids) => invoke("start_drag", { session, ids }),
  closeDir: (session) => invoke("close_dir", { session }),
  searchOpen(path, force, view, onEvent) {
    const channel = new Channel<SearchEvent>();
    channel.onmessage = onEvent;
    return invoke("search_open", { path, force, view, onEvent: channel });
  },
  searchSetView: (session, view) => invoke("search_set_view", { session, view }),
  searchStop: (session) => invoke("search_stop", { session }),
  themes: () => invoke("themes"),
  viewerFor: (ext) => invoke("viewer_for", { ext }),
  readRange: (session, id, offset, len) => invoke("read_range", { session, id, offset, len }),
  setTheme: (id) => invoke("set_theme", { id }),
  aiSettings: () => invoke("ai_settings"),
  setAiEnabled: (enabled) => invoke("set_ai_enabled", { enabled }),
  addAiRoot: (path) => invoke("add_ai_root", { path }),
  removeAiRoot: (path) => invoke("remove_ai_root", { path }),
};
