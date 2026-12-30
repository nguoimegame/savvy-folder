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
