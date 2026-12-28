import type { Ipc } from "../ipc";

/** Đường dẫn đầy đủ của các dòng `ids`. */
export const rowPaths = (ipc: Ipc, session: number, ids: Iterable<number>) => Promise.all([...ids].map((id) => ipc.rowPath(session, id)));
