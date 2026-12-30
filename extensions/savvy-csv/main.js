import { decodeText, sfeViewer } from "/_sdk/sfe-viewer.js";
import { numbersIn, readTable, sortedOrder } from "./table.js";

/** Render roughly this many cells at a time, then render more on scrolling to the end. */
const CELLS = 4000;
/** If there are more columns, render only this many; the last header cell shows the remaining count. */
const COLUMNS = 500;
/** Leading rows sampled to guess which columns are numeric for right-alignment. */
const PROBE = 1000;

function cell(tag, text, className) {
  const element = document.createElement(tag);
  element.textContent = text;
  if (className) element.className = className;
  if (text.length > 40) element.title = text;
  return element;
}

function show({ head, rows, columns: all, separator }) {
  const columns = Math.min(all, COLUMNS);
  const body = document.querySelector("tbody");
  const more = document.querySelector("#more");
  const page = Math.max(20, Math.floor(CELLS / Math.max(1, columns)));
  const list = Array.from({ length: columns }, (_, i) => i);
  const probe = rows.slice(0, PROBE);
  const numeric = list.map((c) => numbersIn(probe.map((row) => row[c] ?? ""), separator) !== null);
  let order = rows.map((_, i) => i);
  let shown = 0;
  let sorted = { column: -1, descending: false };

  function draw() {
    const next = order.slice(shown, shown + page);
    body.append(
      ...next.map((i) => {
        const tr = document.createElement("tr");
        tr.append(cell("td", String(i + 1), "index"), ...list.map((c) => cell("td", rows[i][c] ?? "", numeric[c] ? "number" : "")));
        return tr;
      }),
    );
    shown += next.length;
  }

  /** First click sorts ascending, second descending, third restores file order. */
  function sort(column) {
    if (sorted.column !== column) sorted = { column, descending: false };
    else if (!sorted.descending) sorted = { column, descending: true };
    else sorted = { column: -1, descending: false };
    order = sorted.column < 0 ? rows.map((_, i) => i) : sortedOrder(rows, column, sorted.descending, separator);
    headers.forEach((th, i) => {
      if (i === sorted.column) th.ariaSort = sorted.descending ? "descending" : "ascending";
      else th.removeAttribute("aria-sort");
    });
    body.replaceChildren();
    shown = 0;
    draw();
    // The end sentinel may still be in view: re-observe it so it triggers again.
    watch.unobserve(more);
    watch.observe(more);
  }

  const headers = list.map((c) => {
    const th = cell("th", "", numeric[c] ? "number" : "");
    const button = cell("button", head[c] || String(c + 1));
    button.type = "button";
    button.addEventListener("click", () => sort(c));
    th.append(button);
    return th;
  });
  const top = document.createElement("tr");
  top.append(cell("th", "", "index"), ...headers);
  if (all > columns) top.append(cell("th", `+${all - columns}`, "index"));
  document.querySelector("thead").append(top);
  draw();

  const watch = new IntersectionObserver(
    ([entry]) => {
      if (!entry.isIntersecting || shown >= order.length) return;
      draw();
      watch.unobserve(more);
      watch.observe(more);
    },
    // In a cross-origin iframe, `rootMargin` only works when `root` is specified explicitly.
    { root: document, rootMargin: "600px" },
  );
  watch.observe(more);
}

sfeViewer({
  async open(file, ctx) {
    const bytes = await ctx.readAll();
    const cut = bytes.length < file.size;
    show(readTable(decodeText(bytes, cut), { ext: file.ext.toLowerCase(), cut }));
  },
});
