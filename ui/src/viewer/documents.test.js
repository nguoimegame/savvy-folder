/// Data readers for the Ebook, Email, and SQLite viewers.
import { deflateRawSync } from "node:zlib";
import { expect, it } from "vitest";
import { cleanHtml } from "../../../extensions/savvy-email/html.js";
import { locate, parseXml, readBook } from "../../../extensions/savvy-epub/book.js";
import { openZip } from "../../../extensions/savvy-epub/zip.js";
import { columnsOf, openDatabase, pageOf, tablesOf } from "../../../extensions/savvy-sqlite/data.js";
import initSqlJs from "../../../extensions/savvy-sqlite/vendor/sql.js";

const page = (html) => new DOMParser().parseFromString(html, "text/html").body;
const bytes = (text) => new TextEncoder().encode(text);

it("HTML lạ: bỏ script, form, kiểu, thuộc tính sự kiện và chữ bị giấu", () => {
  const { node, anchors } = cleanHtml(
    page('<style>x</style><script>1</script><div onclick="1" style="color:red" id="a">Chào <b>bạn</b><span style="display: none">giấu</span></div><form><input value=1><p>trong form</p></form><iframe src=x></iframe><table><tr><td colspan="2">ô</td></tr></table><img src="cid:1" alt="ảnh"><a href="javascript:1">link</a>'),
    { image: (src, alt) => Object.assign(document.createElement("img"), { alt: `${src} ${alt}` }), link: (a, href) => (a.title = href) },
  );
  const main = document.createElement("main");
  main.append(node);
  expect(main.querySelectorAll("script, style, iframe, form, input, [onclick], [style], [href], [id]")).toHaveLength(0);
  expect(main.textContent).toBe("Chào bạntrong formôlink");
  expect(main.querySelector("td").colSpan).toBe(2);
  expect(main.querySelector("img").alt).toBe("cid:1 ảnh");
  expect(anchors.get("a").tagName).toBe("DIV");
});

/** Minimal ZIP: even entries compressed, odd entries stored. */
function zip(files) {
  const [parts, directory] = [[], []];
  let at = 0;
  const push = (list, ...chunks) => chunks.forEach((c) => list.push(Buffer.from(c)));
  Object.entries(files).forEach(([name, text], i) => {
    const raw = Buffer.from(text);
    const method = i % 2 ? 0 : 8;
    const data = method ? deflateRawSync(raw) : raw;
    const title = Buffer.from(name);
    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50, 0);
    local.writeUInt16LE(title.length, 26);
    const central = Buffer.alloc(46);
    central.writeUInt32LE(0x02014b50, 0);
    central.writeUInt16LE(method, 10);
    central.writeUInt32LE(data.length, 20);
    central.writeUInt16LE(title.length, 28);
    central.writeUInt32LE(at, 42);
    push(parts, local, title, data);
    push(directory, central, title);
    at += 30 + title.length + data.length;
  });
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt32LE(Buffer.concat(directory).length, 12);
  end.writeUInt32LE(at, 16);
  const all = new Uint8Array(Buffer.concat([...parts, ...directory, end]));
  return { read: async (from, len) => all.slice(from, from + len), size: all.length };
}
const opf = (extra = "") => `<package xmlns="http://www.idpf.org/2007/opf"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Sách</dc:title><dc:creator>A</dc:creator></metadata><manifest><item id="c1" href="ch%201.xhtml" media-type="application/xhtml+xml"/><item id="c2" href="c2.xhtml" media-type="application/xhtml+xml"/><item id="n" href="toc.ncx" media-type="application/x-dtbncx+xml"/>${extra}</manifest><spine toc="n"><itemref idref="c1"/><itemref idref="c2"/></spine></package>`;
const container = '<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OPS/book.opf"/></rootfiles></container>';
const ncx = '<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/"><navMap><navPoint><navLabel><text>Một</text></navLabel><content src="ch%201.xhtml"/><navPoint><navLabel><text>Mục nhỏ</text></navLabel><content src="ch%201.xhtml#s"/></navPoint></navPoint></navMap></ncx>';

it("EPUB: đọc từ ZIP, đúng thứ tự chương và mục lục nhiều tầng", async () => {
  const { read, size } = zip({ "META-INF/container.xml": container, "OPS/book.opf": opf(), "OPS/toc.ncx": ncx, "OPS/ch 1.xhtml": "<p>1</p>" });
  const file = await openZip(read, size);
  const book = await readBook(file);
  expect(book).toMatchObject({ title: "Sách", creator: "A", spine: ["OPS/ch 1.xhtml", "OPS/c2.xhtml"] });
  expect(book.toc).toEqual([
    { label: "Một", depth: 0, path: "OPS/ch 1.xhtml", fragment: "" },
    { label: "Mục nhỏ", depth: 1, path: "OPS/ch 1.xhtml", fragment: "s" },
  ]);
  expect(await file("không có")).toBeNull();
  expect(locate("a/b/c.xhtml", "../x/y%20z.png#k")).toEqual({ path: "a/x/y z.png", fragment: "k" });
});

it("EPUB: sách khóa bản quyền và file không phải ZIP thì báo rõ", async () => {
  const lock = (path) => `<encryption><CipherReference URI="${path}"/></encryption>`;
  const open = async (path) => {
    const { read, size } = zip({ "META-INF/container.xml": container, "OPS/book.opf": opf(), "META-INF/encryption.xml": lock(path) });
    return readBook(await openZip(read, size));
  };
  await expect(open("OPS/c2.xhtml")).rejects.toThrow("khóa bản quyền");
  expect((await open("OPS/font.otf")).spine).toHaveLength(2);
  const junk = bytes("không phải zip ".repeat(10));
  await expect(openZip(async (from, len) => junk.slice(from, from + len), junk.length)).rejects.toThrow("không phải EPUB");
});

it("EPUB: XHTML viết sai có thẻ tự đóng vẫn hiện đủ chữ, chương lặp lại chỉ tính một lần", async () => {
  const page = parseXml(bytes('<html xmlns="http://www.w3.org/1999/xhtml"><head><title/><link rel="x"/></head><body><a id="x"/><p>Chữ&nbsp;này<br/>hiện</p></body></html>'));
  expect(page.body.textContent).toBe("Chữ\u00a0nàyhiện");
  expect(page.querySelector("a").textContent).toBe("");
  const twice = opf().replace('<itemref idref="c2"/>', '<itemref idref="c2"/><itemref idref="c1"/>');
  const { read, size } = zip({ "META-INF/container.xml": container, "OPS/book.opf": twice });
  expect((await readBook(await openZip(read, size))).spine).toEqual(["OPS/ch 1.xhtml", "OPS/c2.xhtml"]);
});

it("SQLite: bảng, khung nhìn, tên lạ, số nguyên lớn, và file ở chế độ WAL", async () => {
  const sql = await initSqlJs();
  const made = new sql.Database();
  made.run(`CREATE TABLE "a ""b" (id INTEGER PRIMARY KEY, n, x BLOB); INSERT INTO "a ""b" VALUES (1, 9007199254740993, x'0102'), (2, NULL, 'chữ'); CREATE VIEW v AS SELECT 1 AS mot;`);
  const file = made.export();
  file[18] = file[19] = 2;
  const db = openDatabase(sql, file);
  expect(tablesOf(db)).toEqual([{ name: 'a "b', view: false }, { name: "v", view: true }]);
  expect(columnsOf(db, 'a "b').map((c) => [c.name, c.type, c.key])).toEqual([["id", "INTEGER", true], ["n", "", false], ["x", "BLOB", false]]);
  const rows = pageOf(db, 'a "b', 0, 10);
  expect(String(rows[0][1])).toBe("9007199254740993");
  expect([...rows[0][2]]).toEqual([1, 2]);
  expect([rows[1][1], rows[1][2]]).toEqual([null, "chữ"]);
  expect(pageOf(db, 'a "b', 1, 10)).toHaveLength(1);
  expect(() => openDatabase(sql, bytes("Thumbs.db không phải SQLite"))).toThrow("SQLite");
});
