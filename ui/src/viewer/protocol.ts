import type { Lang } from "../i18n";
import type { Theme } from "../ipc";

/** Tin nhắn giữa app và trình xem. Mọi tin đều có `sfe: 1` và `openId` của lần mở; chiều đi thì
    `send` của `ViewerHost` tự thêm hai trường đó. */
export type ToViewer =
  | { type: "open"; file: { name: string; ext: string; size: number }; maxBytes: number; theme: Theme; lang: Lang }
  | { type: "theme"; theme: Theme }
  | { type: "data"; req: number; bytes: ArrayBuffer }
  | { type: "denied"; req: number; message: string };

export type FromViewer = { sfe: 1; openId: number } & (
  | { type: "ready" }
  | { type: "shown" }
  | { type: "read"; req: number; offset: number; len: number }
  | { type: "fail"; message: string }
);

/** Mỗi lần đọc tối đa 4 MiB; lệnh Rust cũng từ chối hơn thế. */
export const MAX_READ = 4 * 1024 * 1024;
/** Quá thời gian này mà trình xem chưa vẽ xong thì coi là treo. */
export const TIMEOUT_MS = 5000;
