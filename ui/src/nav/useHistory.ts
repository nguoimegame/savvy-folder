import { useState } from "react";

const KEPT = 100;

/** Tìm kiếm đang mở ở một chỗ. */
export interface SearchPlace {
  query: string;
  /** Vị trí cuộn và mục đang chọn lúc rời đi. */
  top?: number;
  id?: number;
  /** Lần đọc mà `top` và `id` thuộc về. */
  tree?: number;
}
export interface Place {
  path: string;
  /** Có giá trị khi đang tìm trong `path`. */
  search?: SearchPlace;
}

export function useHistory(initial: string) {
  const [at, set] = useState({ back: [] as Place[], now: { path: initial } as Place, forward: [] as Place[] });
  return {
    path: at.now.path,
    search: at.now.search,
    canBack: at.back.length > 0,
    canForward: at.forward.length > 0,
    push: (path: string) =>
      set((h) => (h.now.path === path && !h.now.search ? h : { back: [...h.back, h.now].slice(-KEPT), now: { path }, forward: [] })),
    /** Sửa chỗ hiện tại, không thêm bước Quay lại. */
    update: (search: Place["search"]) => set((h) => ({ ...h, now: { path: h.now.path, search } })),
    back: () => set((h) => (h.back.length ? { back: h.back.slice(0, -1), now: h.back[h.back.length - 1], forward: [h.now, ...h.forward] } : h)),
    forward: () => set((h) => (h.forward.length ? { back: [...h.back, h.now], now: h.forward[0], forward: h.forward.slice(1) } : h)),
  };
}
