import { useState } from "react";
import type { RenameItem } from "../ops/renamePlan";

/** Mỗi hộp thoại và dữ liệu nó cần. Có `session` thì chỉ đúng khi bảng còn ở phiên đó. */
interface Asked {
  /** Xóa vĩnh viễn; giữ đúng các mục lúc hỏi. */
  destroy: { session: number; ids: number[]; what: string };
  /** Đổi tên ô của Bản đồ: ở đó không có dòng để gõ tại chỗ. */
  renameTile: { name: string };
  /** Việc đang đợi mật khẩu của file nén. */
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
  versions: { path: string };
  freeSpace: { path: string };
  compare: { left: string; right: string };
  palette: true;
}

/** Các hộp thoại đang hỏi. Có thể nhiều cái cùng lúc: việc chạy nền có thể cần mật khẩu bất cứ khi nào. */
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
    /** Đang hỏi: mọi thứ phía sau đứng yên. */
    asking: Object.values(shown).some(Boolean),
    ask: <K extends keyof Asked>(what: K, about: Asked[K]) => setAsked((now) => ({ ...now, [what]: about })),
    close: (what: keyof Asked) => setAsked((now) => ({ ...now, [what]: undefined })),
    closeAll: () => setAsked({}),
  };
}
export type Dialogs = ReturnType<typeof useDialogs>;
