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
export interface History {
  back: Place[];
  now: Place;
  forward: Place[];
}

export const startAt = (path: string): History => ({ back: [], now: { path }, forward: [] });
export const push = (h: History, path: string): History =>
  h.now.path === path && !h.now.search ? h : { back: [...h.back, h.now].slice(-KEPT), now: { path }, forward: [] };
/** Sửa chỗ hiện tại, không thêm bước Quay lại. */
export const update = (h: History, search: Place["search"]): History => ({ ...h, now: { path: h.now.path, search } });
export const goBack = (h: History): History =>
  h.back.length ? { back: h.back.slice(0, -1), now: h.back[h.back.length - 1], forward: [h.now, ...h.forward] } : h;
export const goForward = (h: History): History =>
  h.forward.length ? { back: [...h.back, h.now], now: h.forward[0], forward: h.forward.slice(1) } : h;
/** Đi nhiều bước một lúc: số âm là về trước. */
export const jump = (h: History, by: number): History => {
  for (; by < 0; by++) h = goBack(h);
  for (; by > 0; by--) h = goForward(h);
  return h;
};
