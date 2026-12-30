/** Beyond this many edits in one stretch, treat the whole stretch as replaced instead of searching on. */
const MOST_EDITS = 1000;

/** Shortest edit script (Myers) for `a[a0..a1)` and `b[b0..b1)`. Pushes matching index pairs to `out`. */
function myers(a, b, a0, a1, b0, b1, out) {
  const n = a1 - a0;
  const m = b1 - b0;
  if (!n || !m) return;
  const most = Math.min(n + m, MOST_EDITS);
  const width = 2 * most + 3;
  const mid = most + 1;
  const reach = new Int32Array(width);
  const trail = [];
  for (let d = 0; d <= most; d++) {
    // Only diagonals -d-1..d+1 are needed to walk back.
    trail.push(reach.slice(mid - d - 1, mid + d + 2));
    for (let k = -d; k <= d; k += 2) {
      let x = k === -d || (k !== d && reach[mid + k - 1] < reach[mid + k + 1]) ? reach[mid + k + 1] : reach[mid + k - 1] + 1;
      let y = x - k;
      while (x < n && y < m && a[a0 + x] === b[b0 + y]) x++, y++;
      reach[mid + k] = x;
      if (x < n || y < m) continue;
      const found = [];
      for (let e = d; e >= 0; e--) {
        const before = trail[e];
        const at = (diagonal) => before[diagonal + e + 1];
        const from = k1(x - y, e, at);
        const fromX = e ? at(from) : 0;
        const fromY = e ? fromX - from : 0;
        while (x > fromX && y > fromY && a[a0 + x - 1] === b[b0 + y - 1]) found.push([a0 + --x, b0 + --y]);
        x = fromX;
        y = fromY;
      }
      for (let i = found.length - 1; i >= 0; i--) out.push(found[i]);
      return;
    }
  }
}
/** Diagonal the path came from. */
const k1 = (k, d, at) => (k === -d || (k !== d && at(k - 1) < at(k + 1)) ? k + 1 : k - 1);

/** Pairs of items that occur exactly once on both sides and keep their order (patience anchors). */
function anchors(a, b, a0, a1, b0, b1) {
  const seen = new Map();
  for (let i = a0; i < a1; i++) seen.set(a[i], seen.has(a[i]) ? null : { i, j: -1 });
  for (let j = b0; j < b1; j++) {
    const once = seen.get(b[j]);
    if (once) once.j === -1 ? (once.j = j) : seen.set(b[j], null);
  }
  const pairs = [...seen.values()].filter((p) => p && p.j >= 0);
  // Longest increasing run of `j`.
  const tops = [];
  for (const pair of pairs) {
    let low = 0;
    let high = tops.length;
    while (low < high) {
      const half = (low + high) >> 1;
      if (tops[half].j < pair.j) low = half + 1;
      else high = half;
    }
    pair.before = tops[low - 1];
    tops[low] = pair;
  }
  const chain = [];
  for (let p = tops.at(-1); p; p = p.before) chain.push(p);
  return chain.reverse();
}

/** Matching index pairs `[i, j]` of two arrays compared with `===`, in order. */
export function matches(a, b) {
  const out = [];
  let start = 0;
  let endA = a.length;
  let endB = b.length;
  while (start < endA && start < endB && a[start] === b[start]) out.push([start, start++]);
  while (endA > start && endB > start && a[endA - 1] === b[endB - 1]) endA--, endB--;
  let i = start;
  let j = start;
  // The end acts as a last anchor.
  for (const next of [...anchors(a, b, start, endA, start, endB), { i: endA, j: endB }]) {
    // Extend each side of the gap before searching it.
    while (i < next.i && j < next.j && a[i] === b[j]) out.push([i++, j++]);
    let backA = next.i;
    let backB = next.j;
    while (backA > i && backB > j && a[backA - 1] === b[backB - 1]) backA--, backB--;
    myers(a, b, i, backA, j, backB, out);
    for (; backA < next.i; backA++, backB++) out.push([backA, backB]);
    i = next.i;
    j = next.j;
  }
  for (; endA < a.length; endA++, endB++) out.push([endA, endB]);
  return out;
}

export const splitLines = (text) => text.split(/\r\n|\n|\r/);

/** Rows of the side-by-side view: `{ left, right }` are line numbers or -1, `changed` marks differences. */
export function pairLines(left, right, { ignoreSpace = false } = {}) {
  const ids = new Map();
  const id = (line) => {
    const key = ignoreSpace ? line.replace(/\s+/g, "") : line;
    if (!ids.has(key)) ids.set(key, ids.size);
    return ids.get(key);
  };
  const [a, b] = [left.map(id), right.map(id)];
  const rows = [];
  let i = 0;
  let j = 0;
  for (const [nextI, nextJ] of [...matches(a, b), [a.length, b.length]]) {
    while (i < nextI || j < nextJ) rows.push({ left: i < nextI ? i++ : -1, right: j < nextJ ? j++ : -1, changed: true });
    if (nextI < a.length) rows.push({ left: i++, right: j++, changed: false });
  }
  return rows;
}

/** First row of each run of changed rows. */
export const changeStarts = (rows) => rows.flatMap((row, i) => (row.changed && !rows[i - 1]?.changed ? [i] : []));

/** Rows near a change: the changes and `around` rows on each side. */
export function nearChanges(rows, around = 3) {
  const keep = new Uint8Array(rows.length);
  rows.forEach((row, i) => row.changed && keep.fill(1, Math.max(0, i - around), i + around + 1));
  return rows.filter((_, i) => keep[i]);
}

/** Longer lines are compared only from both ends, and drawn in part. */
export const LONG_LINE = 2000;

/** Pieces of two long lines: the same start, the middle that differs, the same end. */
function pairEnds(left, right) {
  const shared = Math.min(left.length, right.length);
  const start = splitsAt(left, right);
  let end = 0;
  while (end < shared - start && left[left.length - 1 - end] === right[right.length - 1 - end]) end++;
  return [left, right].map((line) =>
    [
      { text: line.slice(0, start), changed: false },
      { text: line.slice(start, line.length - end), changed: true },
      { text: line.slice(line.length - end), changed: false },
    ].filter((p) => p.text),
  );
}

/** At most `LONG_LINE` characters of `pieces`, from shortly before character `start`; "…" marks what is left out. */
export function clip(pieces, start = 0) {
  const total = pieces.reduce((sum, p) => sum + p.text.length, 0);
  if (total <= LONG_LINE) return pieces;
  const from = Math.max(0, Math.min(start - 60, total - LONG_LINE));
  const out = from ? [{ text: "…", changed: false }] : [];
  let at = 0;
  for (const { text, changed } of pieces) {
    const part = text.slice(Math.max(0, from - at), Math.max(0, from + LONG_LINE - at));
    if (part) out.push({ text: part, changed });
    at += text.length;
  }
  if (from + LONG_LINE < total) out.push({ text: "…", changed: false });
  return out;
}

/** Where two lines start to differ. */
export function splitsAt(left, right) {
  let i = 0;
  while (i < left.length && i < right.length && left[i] === right[i]) i++;
  return i;
}

/** Pieces `{ text, changed }` of two lines, word by word. */
export function pairWords(left, right) {
  if (left.length > LONG_LINE || right.length > LONG_LINE) return pairEnds(left, right);
  const words = (line) => line.match(/[\p{L}\p{N}\p{M}_]+|\s+|[^]/gu) ?? [];
  const [a, b] = [words(left), words(right)];
  const same = matches(a, b);
  const pieces = (list, kept) => {
    const out = [];
    list.forEach((text, i) => {
      const changed = !kept.has(i);
      if (out.at(-1)?.changed === changed) out.at(-1).text += text;
      else out.push({ text, changed });
    });
    return out;
  };
  return [pieces(a, new Set(same.map((p) => p[0]))), pieces(b, new Set(same.map((p) => p[1])))];
}

/** Position of the first differing byte, or -1 if equal. A shorter file differs where it ends. */
export function firstDifference(a, b) {
  const shared = Math.min(a.length, b.length);
  for (let i = 0; i < shared; i++) if (a[i] !== b[i]) return i;
  return a.length === b.length ? -1 : shared;
}

/** UTF-16 text is full of zero bytes, so it is recognized by its byte order mark. */
export function isBinary(bytes) {
  const mark = (bytes[0] << 8) | bytes[1];
  return mark !== 0xfffe && mark !== 0xfeff && bytes.subarray(0, 8000).includes(0);
}
