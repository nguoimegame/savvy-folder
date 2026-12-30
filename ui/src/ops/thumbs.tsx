import { useState } from "react";
import { useLoaded } from "../lib/hooks";

export type Queue = <T>(job: () => Promise<T>) => Promise<T>;

/** Each thumbnail holds a waiting thread in Rust, so request only a few at a time. */
function queue(lanes: number): Queue {
  let busy = 0;
  const waiting: (() => void)[] = [];
  return async (job) => {
    if (busy < lanes) busy++;
    else await new Promise<void>((go) => waiting.push(go));
    try {
      return await job();
    } finally {
      const next = waiting.shift();
      if (next) next();
      else busy--;
    }
  };
}

/** One queue for the lifetime of a dialog. */
export const useQueue = () => useState(() => queue(4))[0];

/** `name` identifies the picture; `load` is only called again when it changes. */
export function Thumb({ ask, name, load }: { ask: Queue; name: string; load(): Promise<string | null> }) {
  const image = useLoaded(() => ask(load), [ask, name]).value;
  return image ? <img src={image} alt="" width={96} height={96} style={{ objectFit: "contain" }} /> : null;
}
