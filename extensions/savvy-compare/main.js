import { decodeText, sfeCompare } from "/_sdk/sfe-viewer.js";
import { loadWords } from "/_sdk/words.js";
import { LONG_LINE, changeStarts, clip, firstDifference, isBinary, nearChanges, pairLines, pairWords, splitLines, splitsAt } from "./diff.js";
import { buildTree, canOpen, flatten, toCopy } from "./tree.js";

const ROW = 20;
/** Chromium cannot make an element taller than about 33.5 million screen pixels: this fits up to 400% scaling. */
const TALLEST = 8_000_000;
const SIDES = ["left", "right"];
const [bar, note, view] = ["#bar", "#note", "#view"].map((id) => document.querySelector(id));

function make(tag, className, text) {
  const element = document.createElement(tag);
  if (className) element.className = className;
  if (text !== undefined) element.textContent = text;
  return element;
}
function button(label, onClick) {
  const element = make("button", "", label);
  element.type = "button";
  element.addEventListener("click", onClick);
  return element;
}
function toggle(label, checked, onChange) {
  const element = make("label");
  const input = make("input");
  input.type = "checkbox";
  input.checked = checked;
  input.addEventListener("change", () => onChange(input.checked));
  element.append(input, label);
  return element;
}

/** Scrolling list that only builds the rows in view. `draw(i)` returns the element of row `i`. */
function windowed(pane, count, draw) {
  const long = make("div", "long");
  const height = count * ROW;
  const shown = Math.min(height, TALLEST);
  long.style.height = `${shown}px`;
  pane.replaceChildren(long);
  // In a list taller than that, one pixel of scrolling stands for more than one pixel of rows.
  const scale = () => (height > shown ? (height - pane.clientHeight) / (shown - pane.clientHeight) : 1);
  const paint = () => {
    const top = pane.scrollTop * scale();
    const first = Math.max(0, Math.floor(top / ROW) - 10);
    const last = Math.min(count, Math.ceil((top + pane.clientHeight) / ROW) + 10);
    long.replaceChildren(
      ...Array.from({ length: Math.max(0, last - first) }, (_, i) => {
        const row = draw(first + i);
        row.style.top = `${(first + i) * ROW - top + pane.scrollTop}px`;
        return row;
      }),
    );
  };
  pane.onscroll = paint;
  const resized = new ResizeObserver(paint);
  resized.observe(pane);
  paint();
  const scrollTo = (row) => (pane.scrollTop = Math.max(0, row * ROW - pane.clientHeight / 3) / scale());
  return { paint, long, scrollTo, stop: () => resized.disconnect() };
}

/** Whatever the current screen must stop, and its keys. */
let screen = { stop() {}, key() {} };
function show(next) {
  screen.stop();
  screen = next;
}
addEventListener("keydown", (e) => {
  if (!e.ctrlKey && !e.altKey && !e.metaKey && screen.key(e)) e.preventDefault();
});

/** Two files. `back` returns to the folders they came from, where they are called `rel`. */
async function compareFiles(files, ctx, say, back, rel) {
  let gone = false;
  show({ stop: () => (gone = true), key: (e) => e.key === "Escape" && (back ? back() : ctx.close(), true) });
  bar.replaceChildren(...(back ? [button(say("back"), back), make("strong", "", rel)] : []));
  view.replaceChildren();
  note.textContent = say("wait");
  let bytes;
  try {
    bytes = await Promise.all(files.map((file) => file.readAll()));
  } catch (error) {
    if (!back) throw error;
    if (!gone) note.textContent = error.message;
    return;
  }
  if (gone) return;

  const cut = files.some((file, i) => file.isCut(bytes[i]));
  const cutText = cut ? say("cut", Math.floor(ctx.maxBytes / 1048576)) : "";
  const notes = (...texts) => (note.textContent = texts.filter(Boolean).join(" "));
  const at = firstDifference(...bytes);
  const equal = at < 0 && !cut;
  if (bytes.some(isBinary)) {
    // Same leading bytes of cut files prove nothing about the rest.
    if (at < 0) notes(equal ? say("same") : cutText);
    else notes(say("binary", at.toLocaleString(ctx.lang)), cutText);
    return;
  }

  const lines = bytes.map((b, i) => splitLines(decodeText(b, files[i].isCut(b))));
  let ignoreSpace = false;
  let onlyDifferences = false;
  let rows;
  let starts;
  let now = -1;
  // Same width on both sides, so they scroll together. Tabs and wide letters take more than one column.
  const columns = (line) => line.length + (line.match(/\t/g)?.length ?? 0) * 3 + (line.match(/[\u1100-\uffdc]/g)?.length ?? 0);
  const widest = lines.reduce((most, side) => side.reduce((m, line) => Math.max(m, columns(line.slice(0, LONG_LINE))), most), 0);
  const panes = SIDES.map(() => make("div", "pane code"));
  view.replaceChildren(...panes);
  panes.forEach((pane, i) => {
    pane.tabIndex = 0;
    pane.style.setProperty("--digits", String(Math.max(...lines.map((l) => l.length))).length);
    pane.addEventListener("scroll", () => {
      const other = panes[1 - i];
      if (other.scrollTop !== pane.scrollTop) other.scrollTop = pane.scrollTop;
      if (other.scrollLeft !== pane.scrollLeft) other.scrollLeft = pane.scrollLeft;
    });
  });

  let lists = [];
  const words = (row) => {
    const pair = [lines[0][row.left], lines[1][row.right]];
    // Kept, because both sides and every scroll step draw the same row.
    return (row.words ??= pairWords(...pair).map((pieces) => clip(pieces, splitsAt(...pair))));
  };
  const line = (side) => (i) => {
    const row = rows[i];
    const number = side ? row.right : row.left;
    const element = make("div", `row${row.changed ? (number < 0 ? " missing" : " changed") : ""}${i === starts[now] ? " now" : ""}`);
    if (number < 0) return element;
    element.append(make("span", "number", number + 1));
    if (row.changed && row.left >= 0 && row.right >= 0)
      element.append(...words(row)[side].map((p) => (p.changed ? make("mark", "", p.text) : p.text)));
    else element.append(...clip([{ text: lines[side][number] }]).map((p) => p.text));
    return element;
  };
  const go = (step) => {
    if (!starts.length) return;
    now = now < 0 ? (step > 0 ? 0 : starts.length - 1) : Math.min(starts.length - 1, Math.max(0, now + step));
    lists[0].scrollTo(starts[now]);
    lists.forEach((list) => list.paint());
    count.textContent = `${now + 1} / ${starts.length}`;
  };
  const refresh = () => {
    rows = pairLines(...lines, { ignoreSpace });
    if (onlyDifferences) rows = nearChanges(rows);
    starts = changeStarts(rows);
    now = -1;
    lists.forEach((list) => list.stop());
    lists = panes.map((pane, side) => {
      const list = windowed(pane, rows.length, line(side));
      list.long.style.width = `${widest + 14}ch`;
      return list;
    });
    count.textContent = say("count", starts.length);
    previous.disabled = next.disabled = !starts.length;
    notes(!starts.length && (equal ? say("same") : at >= 0 ? say("alike") : ""), cutText);
  };
  const count = make("span", "mute");
  const previous = button(`▲ ${say("prev")}`, () => go(-1));
  const next = button(`▼ ${say("next")}`, () => go(1));
  previous.title = "F7";
  next.title = "F8";
  bar.append(
    previous,
    next,
    count,
    make("span", "space"),
    toggle(say("space"), ignoreSpace, (on) => ((ignoreSpace = on), refresh())),
    toggle(say("only"), onlyDifferences, (on) => ((onlyDifferences = on), refresh())),
  );
  refresh();
  const { key } = screen;
  screen = {
    stop: () => lists.forEach((list) => list.stop()),
    key: (e) => key(e) || ((e.key === "F7" || e.key === "F8") && (go(e.key === "F8" ? 1 : -1), true)),
  };
  panes[0].focus();
}

async function compareFolders(ctx, say) {
  const units = ["byte", "kilobyte", "megabyte", "gigabyte", "terabyte"];
  const size = (bytes) => {
    if (bytes === null) return "";
    const unit = Math.min(units.length - 1, bytes ? Math.floor(Math.log2(bytes) / 10) : 0);
    return new Intl.NumberFormat([ctx.lang, "en"], { style: "unit", unit: units[unit], unitDisplay: "short", maximumFractionDigits: unit ? 1 : 0 }).format(bytes / 1024 ** unit);
  };
  const dates = new Intl.DateTimeFormat([ctx.lang, "en"], { dateStyle: "short", timeStyle: "short" });
  const time = (ms) => (ms === null ? "" : dates.format(ms));

  let content = false;
  let onlyDifferences = false;
  let found;
  let tree;
  let nodes = [];
  const closed = new Set();
  let picked = new Set();
  let at = 0;
  let from = 0;
  let scroll = 0;
  let loading = 0;
  let list;
  let pane;
  let busy = false;
  const count = make("span", "mute");
  const toLeft = button(say("toLeft"), () => copy("left"));
  const toRight = button(say("toRight"), () => copy("right"));

  const chosen = (to) => toCopy(nodes.filter((n) => picked.has(n.rel)), to);
  const paintButtons = () => {
    toLeft.disabled = busy || !chosen("left").length;
    toRight.disabled = busy || !chosen("right").length;
  };
  const paint = () => {
    list?.paint();
    paintButtons();
  };
  const describe = (failure) => {
    const differing = found.diffs.filter((d) => d.status !== "same").length;
    count.textContent = say("count", differing.toLocaleString(ctx.lang));
    note.textContent = [failure, !found.complete && say("part"), found.complete && !differing && say(found.content ? "same" : "quick"), say("skipped")].filter(Boolean).join(" ");
  };
  const item = (i) => {
    const node = nodes[i];
    const { entry } = node;
    const row = make("div", `row item${node.differs ? " differs" : ""}${i === at ? " at" : ""}`);
    row.setAttribute("role", "treeitem");
    row.id = `item-${i}`;
    row.ariaSelected = String(picked.has(node.rel));
    row.ariaLevel = String(node.depth + 1);
    if (node.children?.length) row.ariaExpanded = String(!closed.has(node.rel));
    const name = make("span", "name");
    name.style.paddingInlineStart = `${node.depth * 16}px`;
    const twist = make("span", "twist", node.children?.length ? (closed.has(node.rel) ? "▸" : "▾") : "");
    name.append(twist, `${entry.isFolder ? "📁 " : ""}${node.name}`);
    name.title = node.rel;
    row.append(
      name,
      make("span", "number", size(entry.leftSize)),
      make("span", "number", time(entry.leftModifiedMs)),
      make("span", "state", entry.status === "same" ? (node.differs ? "≠" : "=") : say(entry.status)),
      make("span", "number", size(entry.rightSize)),
      make("span", "number", time(entry.rightModifiedMs)),
    );
    row.addEventListener("mousedown", (e) => {
      if (e.button) return;
      // Choosing redraws the rows, so the browser can neither focus the list nor report a double click.
      e.preventDefault();
      pane.focus();
      if (e.target === twist && node.children?.length) return fold(node, !closed.has(node.rel));
      if (e.detail === 2 && !e.ctrlKey && !e.shiftKey) open(node);
      else choose(i, e);
    });
    return row;
  };
  const choose = (i, { ctrlKey, shiftKey }) => {
    at = i;
    if (shiftKey) picked = new Set(nodes.slice(Math.min(from, i), Math.max(from, i) + 1).map((n) => n.rel));
    else {
      from = i;
      const { rel } = nodes[i];
      if (!ctrlKey) picked = new Set([rel]);
      else if (!picked.delete(rel)) picked.add(rel);
    }
    pane.setAttribute("aria-activedescendant", `item-${i}`);
    paint();
  };
  const layout = () => {
    const here = nodes[at]?.rel;
    nodes = flatten(tree, { closed, onlyDifferences });
    at = Math.max(0, nodes.findIndex((n) => n.rel === here));
    from = at;
    const visible = new Set(nodes.map((n) => n.rel));
    picked = new Set([...picked].filter((rel) => visible.has(rel)));
    list?.stop();
    const top = pane.scrollTop;
    list = windowed(pane, nodes.length, item);
    pane.scrollTop = top;
    paintButtons();
  };
  const fold = (node, close) => {
    if (close) closed.add(node.rel);
    else closed.delete(node.rel);
    layout();
  };
  const open = (node) => {
    if (!node) return;
    if (node.children?.length) return fold(node, !closed.has(node.rel));
    if (!canOpen(node.entry)) return;
    scroll = pane.scrollTop;
    void compareFiles(SIDES.map((side) => ctx.file(side, node.entry)), ctx, say, mount, node.rel);
  };
  const load = async () => {
    const turn = ++loading;
    note.textContent = say("wait");
    const asked = content;
    const next = await ctx.list({ content: asked });
    // A newer request stopped this one, so its result is incomplete.
    if (turn !== loading) return;
    // The checkbox may change before the next result arrives.
    found = { ...next, content: asked };
    tree = buildTree(found.diffs);
    if (pane?.isConnected) {
      describe();
      layout();
    }
  };
  const reload = () => load().catch((error) => pane.isConnected && (note.textContent = error.message));
  const copy = async (to) => {
    const rels = chosen(to);
    if (busy || !rels.length) return;
    busy = true;
    paintButtons();
    try {
      if (await ctx.copy(to, rels)) await load();
    } catch (error) {
      describe(error.message);
    } finally {
      busy = false;
      paintButtons();
      pane.focus();
    }
  };
  const key = (e) => {
    if (e.key === "Escape") return ctx.close(), true;
    if (e.target !== pane) return false;
    const node = nodes[at];
    const page = Math.max(1, Math.floor(pane.clientHeight / ROW) - 1);
    const to = { ArrowDown: at + 1, ArrowUp: at - 1, PageDown: at + page, PageUp: at - page, Home: 0, End: nodes.length - 1 }[e.key];
    if (to !== undefined && nodes.length) {
      const i = Math.min(nodes.length - 1, Math.max(0, to));
      if (i * ROW < pane.scrollTop) pane.scrollTop = i * ROW;
      else if ((i + 1) * ROW > pane.scrollTop + pane.clientHeight) pane.scrollTop = (i + 1) * ROW - pane.clientHeight;
      return choose(i, e), true;
    }
    if (e.key === "Enter") return open(node), true;
    if (!node?.children?.length || (e.key !== "ArrowLeft" && e.key !== "ArrowRight")) return false;
    return fold(node, e.key === "ArrowLeft"), true;
  };
  function mount() {
    pane = make("div", "pane");
    pane.tabIndex = 0;
    pane.setAttribute("role", "tree");
    pane.ariaMultiSelectable = "true";
    show({ stop: () => list?.stop(), key });
    bar.replaceChildren(
      toLeft,
      toRight,
      count,
      make("span", "space"),
      toggle(say("content"), content, (on) => ((content = on), reload())),
      toggle(say("only"), onlyDifferences, (on) => ((onlyDifferences = on), tree && layout())),
    );
    view.replaceChildren(pane);
    if (tree) {
      describe();
      layout();
      pane.scrollTop = scroll;
    }
    pane.focus();
  }
  mount();
  paintButtons();
  await load();
}

sfeCompare({
  async open(left, _right, ctx) {
    const say = await loadWords("savvy-compare", ctx.lang);
    if (left.isFolder) await compareFolders(ctx, say);
    else await compareFiles(SIDES.map((side) => ctx.file(side)), ctx, say);
  },
});
