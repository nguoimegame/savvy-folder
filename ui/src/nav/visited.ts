/** Folders opened in the app, newest first, persisted across sessions. */
import { readStored, texts, writeStored } from "../lib/store";
import { samePath } from "./path";

const KEY = "sfe.visited";
const KEPT = 30;

export const visited = (): string[] => texts(readStored(KEY));

/** Drive roots are not kept: Home and the sidebar always show them. */
export function rememberVisit(path: string) {
  if (/^[a-z]:\\?$/i.test(path)) return;
  writeStored(KEY, [path, ...visited().filter((p) => !samePath(p, path))].slice(0, KEPT));
}

export const forgetVisit = (path: string) => writeStored(KEY, visited().filter((p) => !samePath(p, path)));
export const forgetVisits = () => writeStored(KEY, []);
