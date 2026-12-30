const KEPT = 100;

/** Active search at a location. */
interface SearchPlace {
  query: string;
  /** Scroll position and selected item when leaving. */
  top?: number;
  id?: number;
  /** Load generation that `top` and `id` belong to. */
  tree?: number;
}
export interface Place {
  path: string;
  /** Set when searching inside `path`. */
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
/** Update the current entry without adding a Back step. */
export const update = (h: History, search: Place["search"]): History => ({ ...h, now: { path: h.now.path, search } });
export const goBack = (h: History): History =>
  h.back.length ? { back: h.back.slice(0, -1), now: h.back[h.back.length - 1], forward: [h.now, ...h.forward] } : h;
export const goForward = (h: History): History =>
  h.forward.length ? { back: [...h.back, h.now], now: h.forward[0], forward: h.forward.slice(1) } : h;
/** Move multiple steps at once: negative values go back. */
export const jump = (h: History, by: number): History => {
  for (; by < 0; by++) h = goBack(h);
  for (; by > 0; by--) h = goForward(h);
  return h;
};
