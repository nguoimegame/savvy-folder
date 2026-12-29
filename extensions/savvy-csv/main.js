import { decodeText, sfeViewer } from "/_sdk/sfe-viewer.js";
import { numbersIn, readTable, sortedOrder } from "./table.js";

/** Vẽ khoảng này ô mỗi lần, cuộn tới cuối thì vẽ tiếp. */
const CELLS = 4000;

function cell(tag, text, className) {
  const element = document.createElement(tag);
  element.textContent = text;
  if (className) element.className = className;
  if (text.length > 40) element.title = text;
  return element;
}

function show({ head, rows, columns }) {
  const body = document.querySelector("tbody");
  const more = document.querySelector("#more");
  const page = Math.max(20, Math.floor(CELLS / Math.max(1, columns)));
  const list = Array.from({ length: columns }, (_, i) => i);
  const numeric = list.map((c) => numbersIn(rows.map((row) => row[c] ?? "")) !== null);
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

  /** Bấm lần một xếp tăng, lần hai xếp giảm, lần ba về thứ tự trong file. */
  function sort(column) {
    if (sorted.column !== column) sorted = { column, descending: false };
    else if (!sorted.descending) sorted = { column, descending: true };
    else sorted = { column: -1, descending: false };
    order = sorted.column < 0 ? rows.map((_, i) => i) : sortedOrder(rows, column, sorted.descending);
    headers.forEach((th, i) => {
      if (i === sorted.column) th.ariaSort = sorted.descending ? "descending" : "ascending";
      else th.removeAttribute("aria-sort");
    });
    body.replaceChildren();
    shown = 0;
    draw();
    // Vùng cuối có thể vẫn trong tầm nhìn: theo dõi lại để nó báo thêm lần nữa.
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
  document.querySelector("thead").append(top);
  draw();

  const watch = new IntersectionObserver(
    ([entry]) => {
      if (!entry.isIntersecting || shown >= order.length) return;
      draw();
      watch.unobserve(more);
      watch.observe(more);
    },
    { rootMargin: "600px" },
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
