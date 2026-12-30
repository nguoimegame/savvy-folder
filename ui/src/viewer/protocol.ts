import type { Lang } from "../i18n";
import type { ComparedItem, Theme } from "../ipc";

/** Messages between the app and the viewer. Every message has `sfe: 1` and the session's `openId`;
    for outgoing messages, `ViewerHost`'s `send` adds those two fields automatically. */
export type ToViewer =
  | ({ type: "open"; maxBytes: number; theme: Theme; lang: Lang } & Opening)
  | { type: "theme"; theme: Theme }
  | { type: "data"; req: number; value: unknown }
  | { type: "denied"; req: number; message: string };

/** What the page was opened for: a file to view, or two items to compare. */
export type Opening = { file: { name: string; ext: string; size: number } } | { left: ComparedItem; right: ComparedItem };

/** Requests the page waits on. All but `offset` and `len` are only for comparing. */
export type Request =
  | { type: "read"; offset: number; len: number; side?: unknown; rel?: unknown }
  | { type: "list"; content: unknown }
  | { type: "copy"; to: unknown; rels: unknown };

export type FromViewer = { sfe: 1; openId: number } & (
  | { type: "ready" }
  | { type: "shown" }
  | { type: "close" }
  | (Request & { req: number })
  | { type: "fail"; message: string }
);

/** Maximum 4 MiB per read; the Rust command also rejects anything larger. */
export const MAX_READ = 4 * 1024 * 1024;
/** If the viewer has not finished rendering within this time, consider it hung. */
export const TIMEOUT_MS = 5000;
