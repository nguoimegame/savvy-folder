import { sfeViewer } from "/_sdk/sfe-viewer.js";
import { columnsOf, openDatabase, pageOf, quote, rowsOf, tablesOf } from "./data.js";
import initSqlJs from "./vendor/sql.js";

const PAGE = 100;
const words = {
  vi: { rows: (n) => `${n} dòng`, none: "Không có bảng nào.", list: "Bảng", bad: "Không đọc được bảng này.", view: "khung nhìn" },
  en: { rows: (n) => `${n} rows`, none: "No tables.", list: "Table", bad: "This table cannot be read.", view: "view" },
};

sfeViewer({
  async open(file, ctx) {
    const say = words[ctx.lang] ?? words.vi;
    const bytes = await ctx.readAll();
    if (bytes.length < file.size) throw new Error("Cơ sở dữ liệu quá lớn để xem.");
    const [list, status, main] = ["select", "nav span", "main"].map((s) => document.querySelector(s));
    const db = openDatabase(await initSqlJs(), bytes);
    let tables;
    try {
      tables = tablesOf(db);
    } catch {
      throw new Error("Không đọc được cơ sở dữ liệu này.");
    }
    list.ariaLabel = say.list;
    list.hidden = !tables.length;
    if (!tables.length) return void (status.textContent = say.none);
    list.append(...tables.map(({ name, view }) => new Option(view ? `${name} (${say.view})` : name, name)));

    const cell = (value) => {
      const td = document.createElement("td");
      if (value === null) td.append("NULL");
      else if (value instanceof Uint8Array) td.append(`BLOB, ${value.length.toLocaleString(ctx.lang)} B`);
      else {
        const text = String(value);
        td.append(text.slice(0, 500));
        if (text.length > 40) td.title = text.slice(0, 2000);
        if (typeof value !== "string") td.className = "number";
        return td;
      }
      td.className = "null";
      return td;
    };

    let watch;
    function show({ name, view }) {
      watch?.disconnect();
      status.textContent = "";
      try {
        const [table, head, body, more] = ["table", "thead", "tbody", "div"].map((tag) => document.createElement(tag));
        const top = document.createElement("tr");
        for (const { name: column, type, key } of columnsOf(db, name)) {
          const [th, small] = [document.createElement("th"), document.createElement("small")];
          small.textContent = ` ${type}${key ? " PK" : ""}`;
          th.append(column, small);
          top.append(th);
        }
        head.append(top);
        table.append(head, body);
        more.style.cssText = "position: sticky; left: 0; width: 1px; height: 1px";
        let shown = 0;
        let last = false;
        const draw = () => {
          const rows = pageOf(db, name, shown, PAGE);
          for (const row of rows) {
            const tr = document.createElement("tr");
            for (const value of row) tr.append(cell(value));
            body.append(tr);
          }
          shown += rows.length;
          last = rows.length < PAGE;
        };
        draw();
        main.replaceChildren(table, more);
        main.scrollTo(0, 0);
        watch = new IntersectionObserver(
          ([entry]) => {
            if (!entry.isIntersecting || last) return;
            draw();
            watch.unobserve(more);
            watch.observe(more);
          },
          { root: main, rootMargin: "600px" },
        );
        watch.observe(more);
        // Đếm dòng của khung nhìn có thể rất lâu, nên chỉ đếm bảng.
        if (!view) status.textContent = say.rows(rowsOf(db, `SELECT count(*) FROM ${quote(name)}`)[0][0].toLocaleString(ctx.lang));
      } catch {
        main.replaceChildren(say.bad);
      }
    }
    list.addEventListener("change", () => show(tables[list.selectedIndex]));
    // Mở bảng đầu tiên sau khi báo đã mở: một khung nhìn nặng không làm cả file bị coi là treo.
    setTimeout(() => show(tables[0]), 0);
  },
});
