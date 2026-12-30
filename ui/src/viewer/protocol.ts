import type { Lang } from "../i18n";
import type { Theme } from "../ipc";

/** Messages between the app and the viewer. Every message has `sfe: 1` and the session's `openId`;
    for outgoing messages, `ViewerHost`'s `send` adds those two fields automatically. */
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

/** Maximum 4 MiB per read; the Rust command also rejects anything larger. */
export const MAX_READ = 4 * 1024 * 1024;
/** If the viewer has not finished rendering within this time, consider it hung. */
export const TIMEOUT_MS = 5000;
