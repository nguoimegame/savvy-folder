import { useState } from "react";

const KEPT = 100;

export function useHistory(initial: string) {
  const [at, set] = useState({ back: [] as string[], path: initial, forward: [] as string[] });
  return {
    path: at.path,
    canBack: at.back.length > 0,
    canForward: at.forward.length > 0,
    push: (path: string) => set((h) => (h.path === path ? h : { back: [...h.back, h.path].slice(-KEPT), path, forward: [] })),
    back: () => set((h) => (h.back.length ? { back: h.back.slice(0, -1), path: h.back[h.back.length - 1], forward: [h.path, ...h.forward] } : h)),
    forward: () => set((h) => (h.forward.length ? { back: [...h.back, h.path], path: h.forward[0], forward: h.forward.slice(1) } : h)),
  };
}
