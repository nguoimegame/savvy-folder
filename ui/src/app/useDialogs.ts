import { useState } from "react";
import type { RenameItem } from "../ops/renamePlan";

/** Each dialog and its required data. When `session` is present, it is only valid while the table
    is still on that session. */
interface Asked {
  /** Permanent delete; keeps the exact items from when the prompt opened. */
  destroy: { session: number; ids: number[]; what: string };
  /** Rename a Space map tile: there is no inline row to edit there. */
  renameTile: { name: string };
  /** Job waiting for an archive password. */
  password: { retry(): void };
  cleanup: { session: number };
  names: { session: number; ids: number[] };
  rules: { session: number };
  habits: { session: number };
  roundup: { session: number };
  renameMany: { session: number; items: RenameItem[] };
  images: { session: number; ids: number[] };
  duplicates: { path: string };
  similar: { path: string };
  poorPhotos: { path: string };
  versions: { path: string };
  freeSpace: { path: string };
  apps: true;
  performance: true;
  compare: { left: string; right: string };
  palette: true;
}

/** Active dialogs. Multiple can be open at once: a background job may need a password at any time. */
export function useDialogs(session: number | undefined, onMap: boolean) {
  const [asked, setAsked] = useState<Partial<Asked>>({});
  const current = <T extends { session: number }>(it?: T) => (it?.session === session ? it : undefined);
  const shown: Partial<Asked> = {
    ...asked,
    destroy: current(asked.destroy),
    cleanup: current(asked.cleanup),
    names: current(asked.names),
    rules: current(asked.rules),
    habits: current(asked.habits),
    roundup: current(asked.roundup),
    renameMany: current(asked.renameMany),
    images: current(asked.images),
    renameTile: onMap ? asked.renameTile : undefined,
  };
  return {
    shown,
    /** Prompting: everything behind stays idle. */
    asking: Object.values(shown).some(Boolean),
    ask: <K extends keyof Asked>(what: K, about: Asked[K]) => setAsked((now) => ({ ...now, [what]: about })),
    close: (what: keyof Asked) => setAsked((now) => ({ ...now, [what]: undefined })),
    closeAll: () => setAsked({}),
  };
}
export type Dialogs = ReturnType<typeof useDialogs>;
