import { useEffect, useState } from "react";
import { Icon, type IconName } from "../Icon";
import type { Details, Ipc, Row } from "../ipc";

const KEPT = 600;
/** Loại file mà ảnh thu nhỏ cho biết nội dung. */
const PICTURED = new Set("jpg jpeg png gif bmp webp tif tiff heic ico svg mp4 mkv mov avi wmv webm pdf psd".split(" "));
/** Loại mà mỗi file có một icon riêng. */
const OWN_ICON = new Set("exe lnk ico url msi scr".split(" "));

const cache = new Map<string, string | null>();
const waiting: (() => Promise<void>)[] = [];
let running = false;

/** Mỗi lúc một lời gọi; mục vừa cuộn tới được vẽ trước. */
async function pump() {
  if (running) return;
  running = true;
  while (waiting.length) await waiting.pop()!();
  running = false;
}

const details = new Map<string, Details | null>();

export const clearThumbs = () => (cache.clear(), details.clear());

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
  const [, redraw] = useState(0);

  useEffect(() => {
    if (key === undefined || cache.has(key)) return;
    let gone = false;
    const job = async () => {
      if (gone) return;
      if (!cache.has(key)) {
        const image = await ipc.thumbnail(session, row.id, size, !pictured).catch(() => null);
        cache.set(key, image);
        if (cache.size > KEPT) cache.delete(cache.keys().next().value!);
      }
      if (!gone) redraw((n) => n + 1);
    };
    waiting.push(job);
    void pump();
    return () => void (gone = true);
  }, [key]);

  const image = key === undefined ? undefined : cache.get(key);
  return image ? <img className="thumb" src={image} alt="" draggable={false} width={size} height={size} /> : <Icon name={fallback} />;
}

/** Một thuộc tính phải mở file mới đọc được; chỉ xin cho các dòng đang hiện. */
export function Detail({ ipc, session, row, field }: { ipc: Ipc; session: number; row: Row; field: keyof Details }) {
  const key = `${session}:${row.id}:${row.modifiedMs}`;
  const [, redraw] = useState(0);
  useEffect(() => {
    if (row.kind !== "file" || details.has(key)) return;
    let gone = false;
    waiting.push(async () => {
      if (gone) return;
      if (!details.has(key)) {
        details.set(key, await ipc.itemDetails(session, row.id).catch(() => null));
        if (details.size > KEPT) details.delete(details.keys().next().value!);
      }
      if (!gone) redraw((n) => n + 1);
    });
    void pump();
    return () => void (gone = true);
  }, [key]);
  return <>{details.get(key)?.[field]}</>;
}
