import { useEffect, useState } from "react";

/** Count of items `ask` found in the current folder. `done` and `rules` change when files or rules
    change. */
export function useRuleHits(ask: (session: number) => Promise<unknown[]>, session: number | undefined, done: unknown, rules: number): number {
  const [found, setFound] = useState<{ session: number; count: number }>();
  useEffect(() => {
    if (session === undefined) return;
    let wanted = true;
    ask(session).then(
      (items) => wanted && setFound({ session, count: items.length }),
      // If unreadable, simply hide the button.
      () => wanted && setFound(undefined),
    );
    return () => {
      wanted = false;
    };
  }, [ask, session, done, rules]);
  return found && found.session === session ? found.count : 0;
}
