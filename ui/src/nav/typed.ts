/** Typed addresses, newest first, persisted across sessions. */
import { readStored, texts, writeStored } from "../lib/store";

const KEY = "sfe.addresses";
const KEPT = 20;

export const typed = (): string[] => texts(readStored(KEY));

export function remember(text: string) {
  const rest = typed().filter((t) => t.toLowerCase() !== text.toLowerCase());
  writeStored(KEY, [text, ...rest].slice(0, KEPT));
}
