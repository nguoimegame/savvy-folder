/** Persistent UI storage across launches. Best-effort: app still runs if corrupted or blocked. */

/** `undefined` if unset or corrupted. Callers validate the parsed shape. */
export function readStored(key: string): unknown {
  try {
    return JSON.parse(localStorage.getItem(key) ?? "null") ?? undefined;
  } catch {
    return undefined;
  }
}

export function writeStored(key: string, value: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // full or blocked: next launch falls back to defaults
  }
}

/** Strings in a list read from storage. */
export const texts = (list: unknown): string[] => (Array.isArray(list) ? list.filter((t): t is string => typeof t === "string") : []);
