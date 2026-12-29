import { useEffect, useState } from "react";

/** Số thứ `ask` tìm thấy trong thư mục đang mở. `done` và `rules` đổi khi file hay luật vừa đổi. */
export function useRuleHits(ask: (session: number) => Promise<unknown[]>, session: number | undefined, done: unknown, rules: number): number {
  const [found, setFound] = useState<{ session: number; count: number }>();
  useEffect(() => {
    if (session === undefined) return;
    let wanted = true;
    ask(session).then(
      (items) => wanted && setFound({ session, count: items.length }),
      // Không xem được thì chỉ là không hiện nút.
      () => wanted && setFound(undefined),
    );
    return () => {
      wanted = false;
    };
  }, [ask, session, done, rules]);
  return found && found.session === session ? found.count : 0;
}
