import type { Ipc } from "../ipc";

/** Full paths of rows `ids`. */
export const rowPaths = (ipc: Ipc, session: number, ids: Iterable<number>) => Promise.all([...ids].map((id) => ipc.rowPath(session, id)));
