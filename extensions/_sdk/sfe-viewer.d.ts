export interface ViewerFile {
  name: string;
  ext: string;
  size: number;
}
export interface ViewerContext {
  /** Reads a slice of the open file within the manifest's `maxBytes` limit. */
  read(offset: number, len: number): Promise<Uint8Array<ArrayBuffer>>;
  /** Entire file, or the leading portion if the file is larger than `maxBytes`. */
  readAll(): Promise<Uint8Array<ArrayBuffer>>;
  /** Decodes `readAll` as text: UTF-8, UTF-16 with BOM, and finally windows-1258. */
  text(): Promise<string>;
  /** Theme when the file was opened. If it changes later, `theme()` is called. */
  theme: { appearance: "light" | "dark"; tokens: Record<string, string> };
  /** Current app UI language as a BCP 47 tag: `vi`, `en`, `pt-BR`, `sr-Latn`… */
  lang: string;
}
export function sfeViewer(viewer: {
  open(file: ViewerFile, ctx: ViewerContext): void | Promise<void>;
  theme?(theme: { appearance: "light" | "dark"; tokens: Record<string, string> }): void;
}): void;
export function decodeText(bytes: Uint8Array, truncated: boolean): string;

export type CompareSide = "left" | "right";
export interface CompareItem {
  name: string;
  isFolder: boolean;
  size: number;
}
export interface CompareEntry {
  /** Path relative to both folders, separated by `\\`. */
  rel: string;
  status: "same" | "onlyLeft" | "onlyRight" | "newerLeft" | "newerRight" | "different" | "unknown";
  /** A folder on one side only is listed once, without its contents. */
  isFolder: boolean;
  leftSize: number | null;
  rightSize: number | null;
  leftModifiedMs: number | null;
  rightModifiedMs: number | null;
}
export interface CompareContext {
  /** One of the two files, or a file of a folder returned by `list`. */
  /** Reads go to the current end of the file; `isCut` tells whether `maxBytes` cut the result of `readAll` short. */
  file(side: CompareSide, entry?: CompareEntry): Pick<ViewerContext, "read" | "readAll" | "text"> & { size: number; isCut(bytes: Uint8Array): boolean };
  /** Items of the two folders. `content` compares bytes instead of modification times. */
  list(options?: { content?: boolean }): Promise<{ diffs: CompareEntry[]; complete: boolean }>;
  /** Asks the user, then copies to side `to`. Resolves to `false` if the user declines. */
  copy(to: CompareSide, rels: string[]): Promise<boolean>;
  close(): void;
  maxBytes: number;
  theme: ViewerContext["theme"];
  lang: string;
}
export function sfeCompare(page: {
  open(left: CompareItem, right: CompareItem, ctx: CompareContext): void | Promise<void>;
  theme?(theme: ViewerContext["theme"]): void;
}): void;
