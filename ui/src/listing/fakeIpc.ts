import type { AiView, Ipc, ListEvent, Manifest, Page, Places, Row, SfeError, SpaceEvent, SpaceOpened, SpaceRow, ThemeList, TileMap, TileRequest, View } from "../ipc";

const folder: SpaceRow = { id: 0, name: "x", ext: "", kind: "folder", size: 0, files: 0, modifiedMs: 0, unreadable: false };

export const view = (over: Partial<View> = {}): View => ({ key: "name", desc: false, filter: "", showHidden: false, ...over });

/** IPC giả: giữ danh sách trong bộ nhớ, có thể giữ lại câu trả lời của rows() để thử trang về muộn. */
export function fakeIpc(names: string[], opts: { fail?: SfeError } = {}) {
  const files: Row[] = names.map((name, id) => ({ id, name, ext: "txt", kind: "file", size: 10, modifiedMs: 0, cloudOnly: false }));
  let order = files;
  let version = 1;
  let held: Array<() => void> = [];
  const ipc = {
    holdRows: false,
    opened: 0,
    releaseRows() {
      const now = held.reverse();
      held = [];
      now.forEach((resolve) => resolve());
    },
    initialPath: async () => "C:\\x",
    async openDir(_path: string, _view: View, onEvent: (e: ListEvent) => void) {
      ipc.opened++;
      queueMicrotask(() => onEvent(opts.fail ? { type: "failed", error: opts.fail } : { type: "done", version, total: order.length }));
      return ipc.opened;
    },
    rows(_session: number, start: number, len: number): Promise<Page> {
      const page = { version, total: order.length, rows: order.slice(start, start + len) };
      if (!ipc.holdRows) return Promise.resolve(page);
      return new Promise((resolve) => held.push(() => resolve(page)));
    },
    async setView(_session: number, next: View) {
      const found = files.filter((f) => f.name.includes(next.filter));
      order = next.desc ? found.reverse() : found;
      return ++version;
    },
    rowPath: async (_session: number, id: number) => `C:\\x\\${files[id].name}`,
    showContextMenu: async () => "cancelled" as const,
    startDrag: async () => "cancelled" as const,
    openItem: async (_session: number, _id: number) => {},
    findIds: async (_session: number, _names: string[]): Promise<number[]> => [],
    idsIn: async (_session: number, start: number, end: number) => order.slice(start, end + 1).map((f) => f.id),
    visibleIds: async (_session: number, ids: number[]) => ids.filter((id) => order.some((f) => f.id === id)),
    namesOf: async (_session: number, ids: number[]) => ids.map((id) => files[id].name),
    places: async (): Promise<Places> => ({ folders: [], drives: [] }),
    extensionProblems: async (): Promise<ThemeList["problems"]> => [],
    closeDir: async () => {},
    themes: async (): Promise<ThemeList> => ({ selected: "system", themes: [], problems: [] }),
    setTheme: async (_id: string) => {},
    ai: { enabled: false, roots: [], mcpCommand: "C:\\app\\sfe.exe" } as AiView,
    aiSettings: async (): Promise<AiView> => ({ ...ipc.ai }),
    setAiEnabled: async (enabled: boolean): Promise<AiView> => (ipc.ai = { ...ipc.ai, enabled }),
    addAiRoot: async (path: string): Promise<AiView> => (ipc.ai = { ...ipc.ai, roots: [...ipc.ai.roots, path] }),
    removeAiRoot: async (path: string): Promise<AiView> => (ipc.ai = { ...ipc.ai, roots: ipc.ai.roots.filter((r) => r !== path) }),
    viewerFor: async (_ext: string): Promise<Manifest | null> => null,
    readRange: async (_session: number, _id: number, _offset: number, len: number) => new ArrayBuffer(len),
    spaceOpen: async (_path: string, _force: boolean, _onEvent: (e: SpaceEvent) => void): Promise<SpaceOpened> => ({ session: 1, focus: 0, scannedMs: null, gap: false }),
    spaceTiles: async (_session: number, _request: TileRequest): Promise<TileMap> => ({ version: 1, focus: folder, tiles: [] }),
    spaceRow: async (_session: number, id: number): Promise<SpaceRow> => ({ ...folder, id }),
    spacePath: async (_session: number, id: number) => `C:\\x\\${id}`,
    spaceMenu: async (_session: number, _id: number) => "cancelled" as const,
    spaceOpenItem: async (_session: number, _id: number) => {},
    spaceStop: async (_session: number) => {},
    spaceClose: async () => {},
  };
  return ipc satisfies Ipc;
}
