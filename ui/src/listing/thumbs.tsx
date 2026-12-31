import { useEffect, useState } from "react";
import { Icon, type IconName } from "../Icon";
import type { Details, Ipc, Row } from "../ipc";

const KEPT = 600;
/** File types whose thumbnails show their content. */
const PICTURED = new Set("jpg jpeg png gif bmp webp tif tiff heic ico svg mp4 mkv mov avi wmv webm pdf psd".split(" "));
/** File types where each file has its own icon. */
const OWN_ICON = new Set("exe lnk ico url msi scr".split(" "));

/** Matches the number of rendering processes in Rust. */
const AT_ONCE = 4;

const cache = new Map<string, string | null>();
const details = new Map<string, Details | null>();
const waiting: (() => Promise<void>)[] = [];
/** In-flight keys: multiple rows sharing a key trigger only one request. */
const asking = new Map<string, Promise<void>>();
let running = 0;

/** Limit concurrent requests; recently scrolled-to items render first. */
function pump() {
  while (running < AT_ONCE && waiting.length) {
    running++;
    void waiting.pop()!().then(() => {
      running--;
      pump();
    });
  }
}

export const clearThumbs = () => (cache.clear(), details.clear(), asking.clear());

/**
 * Value of `key` in `store`; queues a request if missing. Dropped if the row scrolls away before
 * its turn.
 */
function useAsked<T>(store: Map<string, T | null>, key: string | undefined, ask: () => Promise<T | null>) {
  const [, redraw] = useState(0);
  useEffect(() => {
    if (key === undefined || store.has(key)) return;
    let gone = false;
    const show = () => {
      if (!gone) redraw((n) => n + 1);
    };
    waiting.push(async () => {
      if (gone) return;
      if (store.has(key)) return show();
      const asked = asking.get(key);
      // Another row is already fetching it: piggyback without taking a slot.
      if (asked) return void asked.then(show);
      const answer = ask()
        .catch(() => null)
        .then((value) => {
          store.set(key, value);
          if (store.size > KEPT) store.delete(store.keys().next().value!);
          asking.delete(key);
        });
      asking.set(key, answer);
      await answer;
      show();
    });
    pump();
    return () => void (gone = true);
  }, [key]);
  return key === undefined ? undefined : store.get(key);
}

interface Props {
  ipc: Ipc;
  session: number;
  row: Row;
  size: number;
  /** Render file content when the type supports thumbnails; otherwise fetch only the icon. */
  content: boolean;
  fallback: IconName;
}

/** Thumbnail or icon for an item; falls back to the app's built-in icon while loading or on failure. */
export function Thumb({ ipc, session, row, size, content, fallback }: Props) {
  const pictured = content && PICTURED.has(row.ext);
  // Folders keep themed icons. Type icons are shared across all files with the same extension.
  const key =
    row.kind === "folder"
      ? undefined
      : pictured || OWN_ICON.has(row.ext) || !row.ext
        ? `${session}:${row.id}:${row.modifiedMs}:${size}`
        : `.${row.ext}:${size}`;
  const image = useAsked(cache, key, () => ipc.thumbnail(session, row.id, size, !pictured));
  return image ? <img className="thumb" src={image} alt="" draggable={false} width={size} height={size} /> : <Icon name={fallback} />;
}

/** Like `Thumb`, for a file on the Home page, which has no session. `stamp` changes when it is reopened. */
export function FileThumb({ ipc, path, ext, stamp, fallback }: { ipc: Ipc; path: string; ext: string; stamp: number | null; fallback: IconName }) {
  const size = 32;
  const pictured = PICTURED.has(ext);
  const key = pictured || OWN_ICON.has(ext) || !ext ? `${path}:${stamp}:${size}` : `.${ext}:${size}`;
  const image = useAsked(cache, key, () => ipc.homeThumb(path, size, !pictured));
  return image ? <img className="thumb" src={image} alt="" draggable={false} /> : <Icon name={fallback} />;
}

/** A property that requires opening the file to read; requested only for visible rows. */
export function Detail({ ipc, session, row, field }: { ipc: Ipc; session: number; row: Row; field: keyof Details }) {
  const key = row.kind === "file" ? `${session}:${row.id}:${row.modifiedMs}` : undefined;
  return <>{useAsked(details, key, () => ipc.itemDetails(session, row.id))?.[field]}</>;
}
