export interface ViewerFile {
  name: string;
  ext: string;
  size: number;
}
export interface ViewerContext {
  /** Đọc một đoạn của file đang mở, trong phạm vi `maxBytes` của manifest. */
  read(offset: number, len: number): Promise<Uint8Array<ArrayBuffer>>;
  /** Cả file, hoặc phần đầu nếu file lớn hơn `maxBytes`. */
  readAll(): Promise<Uint8Array<ArrayBuffer>>;
  /** `readAll` giải mã thành chữ: UTF-8, UTF-16 có BOM, cuối cùng là windows-1258. */
  text(): Promise<string>;
  /** Theme lúc mở file. Đổi về sau thì `theme()` được gọi. */
  theme: { appearance: "light" | "dark"; tokens: Record<string, string> };
  /** Ngôn ngữ giao diện app đang dùng, dạng BCP 47: `vi`, `en`, `pt-BR`, `sr-Latn`… */
  lang: string;
}
export function sfeViewer(viewer: {
  open(file: ViewerFile, ctx: ViewerContext): void | Promise<void>;
  theme?(theme: { appearance: "light" | "dark"; tokens: Record<string, string> }): void;
}): void;
export function decodeText(bytes: Uint8Array, truncated: boolean): string;
