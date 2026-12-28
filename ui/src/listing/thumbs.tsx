import { useEffect, useState } from "react";
import { Icon, type IconName } from "../Icon";
import type { Details, Ipc, Row } from "../ipc";

const KEPT = 600;
/** Loại file mà ảnh thu nhỏ cho biết nội dung. */
const PICTURED = new Set("jpg jpeg png gif bmp webp tif tiff heic ico svg mp4 mkv mov avi wmv webm pdf psd".split(" "));
/** Loại mà mỗi file có một icon riêng. */
const OWN_ICON = new Set("exe lnk ico url msi scr".split(" "));

/** Bằng số tiến trình vẽ phía Rust. */
const AT_ONCE = 4;

const cache = new Map<string, string | null>();
const details = new Map<string, Details | null>();
const waiting: (() => Promise<void>)[] = [];
/** Các khóa đang hỏi: nhiều dòng cùng khóa thì chỉ hỏi một lần. */
const asking = new Map<string, Promise<void>>();
let running = 0;

/** Mỗi lúc vài lời gọi; mục vừa cuộn tới được vẽ trước. */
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

/** Giá trị của `key` trong `store`; chưa có thì xếp hàng hỏi. Dòng bị cuộn đi trước khi tới lượt thì bỏ. */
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
      // Dòng khác đang hỏi: chờ ké, không chiếm chỗ.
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
  /** Vẽ nội dung file khi loại đó có ảnh; không thì chỉ lấy icon. */
  content: boolean;
  fallback: IconName;
}

/** Ảnh của một mục; chưa có hay không vẽ được thì là icon của app. */
export function Thumb({ ipc, session, row, size, content, fallback }: Props) {
  const pictured = content && PICTURED.has(row.ext);
  // Thư mục giữ icon theo giao diện. Icon theo loại thì dùng chung cho mọi file cùng đuôi.
  const key =
    row.kind === "folder"
      ? undefined
      : pictured || OWN_ICON.has(row.ext) || !row.ext
        ? `${session}:${row.id}:${row.modifiedMs}:${size}`
        : `.${row.ext}:${size}`;
  const image = useAsked(cache, key, () => ipc.thumbnail(session, row.id, size, !pictured));
  return image ? <img className="thumb" src={image} alt="" draggable={false} width={size} height={size} /> : <Icon name={fallback} />;
}

/** Một thuộc tính phải mở file mới đọc được; chỉ xin cho các dòng đang hiện. */
export function Detail({ ipc, session, row, field }: { ipc: Ipc; session: number; row: Row; field: keyof Details }) {
  const key = row.kind === "file" ? `${session}:${row.id}:${row.modifiedMs}` : undefined;
  return <>{useAsked(details, key, () => ipc.itemDetails(session, row.id))?.[field]}</>;
}
