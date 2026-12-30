import type { Group } from "../ipc";

/** A visual row on screen: a group header, or `n` items starting at `start`. */
export interface Line {
  header?: Group;
  start: number;
  n: number;
}

/** Layout of `total` items into rows of `across` cells, starting each group on a new row. */
export function lines(total: number, across: number, groups: Group[] = []) {
  // Ignore groups from the previous order if they do not match the new item count.
  const grouped = groups.length > 0 && groups.reduce((sum, g) => sum + g.count, 0) === total;
  let line = 0;
  let start = 0;
  const parts = (grouped ? groups : [{ label: "", count: total }]).map((group) => {
    const part = { first: line, start, count: group.count, head: grouped ? 1 : 0, group };
    line += part.head + Math.ceil(group.count / across);
    start += group.count;
    return part;
  });
  /** Last element whose `key` is at most `value`. */
  const last = (key: "first" | "start", value: number) => {
    let low = 0;
    let high = parts.length - 1;
    while (low < high) {
      const mid = (low + high + 1) >> 1;
      if (parts[mid][key] <= value) low = mid;
      else high = mid - 1;
    }
    return parts[low];
  };
  const at = (index: number): Line => {
    const part = last("first", index);
    const row = index - part.first - part.head;
    if (row < 0) return { header: part.group, start: part.start, n: 0 };
    return { start: part.start + row * across, n: Math.min(across, part.count - row * across) };
  };
  const lineOf = (index: number) => {
    const part = last("start", index);
    return part.first + part.head + Math.floor((index - part.start) / across);
  };
  /** Item `by` rows away in the same column, skipping group headers. */
  const move = (index: number, by: number) => {
    let here = lineOf(index);
    const column = index - at(here).start;
    const step = Math.sign(by);
    let found = at(here);
    for (let left = Math.abs(by); left > 0; ) {
      here += step;
      if (here < 0 || here >= line) break;
      const next = at(here);
      if (next.header) continue;
      found = next;
      left--;
    }
    return found.start + Math.min(column, found.n - 1);
  };
  return { count: line, at, lineOf, move };
}
