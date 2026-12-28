import { useEffect, useSyncExternalStore } from "react";
import type { Ipc, Row } from "../ipc";
import { formatSize } from "./format";

/** Tính quá nhiều thư mục một lúc thì ổ đĩa đọc loạn, chậm hơn. */
const AT_ONCE = 2;

interface Store {
  sizes: Map<string, number | null>;
  waiting: Map<string, () => Promise<number | null>>;
  running: Set<string>;
  listeners: Set<() => void>;
  version: number;
}

const stores = new WeakMap<Ipc, Store>();
function storeOf(ipc: Ipc): Store {
  let store = stores.get(ipc);
  if (!store) stores.set(ipc, (store = { sizes: new Map(), waiting: new Map(), running: new Set(), listeners: new Set(), version: 0 }));
  return store;
}

function pump(store: Store) {
  for (const [key, work] of store.waiting) {
    if (store.running.size >= AT_ONCE) return;
    store.waiting.delete(key);
    store.running.add(key);
    void work()
      .catch(() => null)
      .then((size) => {
        store.running.delete(key);
        store.sizes.set(key, size);
        store.version++;
        store.listeners.forEach((f) => f());
        pump(store);
      });
  }
}

/** Ô Dung lượng của một dòng thư mục: chỉ dòng đang thấy mới được tính. */
export function FolderSize({ ipc, session, row }: { ipc: Ipc; session: number; row: Row }) {
  const store = storeOf(ipc);
  const key = `${session}:${row.id}:${row.modifiedMs}`;
  useSyncExternalStore(
    (listen) => (store.listeners.add(listen), () => void store.listeners.delete(listen)),
    () => store.version,
  );
  useEffect(() => {
    if (store.sizes.has(key) || store.running.has(key)) return;
    store.waiting.set(key, () => ipc.folderSize(session, row.id));
    pump(store);
    // Cuộn đi trước khi tới lượt thì bỏ.
    return () => void store.waiting.delete(key);
  }, [store, key]);
  const size = store.sizes.get(key);
  if (size === undefined) return <span className="mute">…</span>;
  if (size === null) return null;
  let largest = 1;
  for (const [other, value] of store.sizes) if (other.startsWith(`${session}:`)) largest = Math.max(largest, value ?? 0);
  return (
    <span className="folder-size" style={{ "--part": `${(size / largest) * 100}%` } as React.CSSProperties}>
      {formatSize(size)}
    </span>
  );
}
