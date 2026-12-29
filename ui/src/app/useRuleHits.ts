import { useEffect, useState } from "react";
import type { Ipc } from "../ipc";

/** Số file trong thư mục đang mở khớp luật sắp xếp. `done` và `rules` đổi khi file hay luật vừa đổi. */
export function useRuleHits(ipc: Ipc, session: number | undefined, done: unknown, rules: number): number {
  const [found, setFound] = useState<{ session: number; count: number }>();
  useEffect(() => {
    if (session === undefined) return;
    let wanted = true;
    ipc.rulesPreview(session).then(
      (items) => wanted && setFound({ session, count: items.length }),
      // Không xem được thì chỉ là không hiện nút.
      () => wanted && setFound(undefined),
    );
    return () => {
      wanted = false;
    };
  }, [ipc, session, done, rules]);
  return found && found.session === session ? found.count : 0;
}
