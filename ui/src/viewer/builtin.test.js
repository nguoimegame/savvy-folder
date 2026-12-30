/// Built-in viewers in extensions/: parts that do not require a real browser.
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { expect, it } from "vitest";
import { highlight, languageOf } from "../../../extensions/savvy-code/highlight.js";
import { numbersIn, readTable, sortedOrder } from "../../../extensions/savvy-csv/table.js";
import { missingLetters, vietnamese } from "../../../extensions/savvy-font/letters.js";
import { render } from "../../../extensions/savvy-markdown/render.js";

const root = resolve(process.cwd(), "..", "extensions");
const lines = (path) => readFileSync(path, "utf8").replaceAll("\r\n", "\n");
const read = (...path) => lines(join(root, ...path));
const draw = (source) => {
  const main = document.createElement("main");
  const { node, codes } = render(source);
  main.append(node);
  return { main, codes };
};

it("thư viện chép trong extensions/ khớp bản khai báo ở package.json", () => {
  const modules = join(process.cwd(), "node_modules");
  for (const [from, to] of [
    ["@highlightjs/cdn-assets/es/highlight.min.js", "savvy-code/vendor/highlight.min.js"],
    ["@highlightjs/cdn-assets/es/languages/dos.min.js", "savvy-code/vendor/dos.min.js"],
    ["@highlightjs/cdn-assets/es/languages/powershell.min.js", "savvy-code/vendor/powershell.min.js"],
    ["marked/lib/marked.esm.js", "savvy-markdown/vendor/marked.esm.js"],
    ["libheif-js/libheif-wasm/libheif-bundle.mjs", "savvy-photo/vendor/libheif.js"],
  ]) {
    expect(read(to) === lines(join(modules, from)).replace(/\n\/\/# sourceMappingURL=.*\s*$/, "\n"), `${to}: chạy node scripts/vendor-viewers.mjs`).toBe(true);
  }
  // Bundled libraries: the first line records the bundled version.
  for (const [name, to] of [["three", "savvy-3d/vendor/three.js"], ["utif2", "savvy-photo/vendor/utif.js"], ["sql.js", "savvy-sqlite/vendor/sql.js"], ["postal-mime", "savvy-email/vendor/postal-mime.js"]]) {
    const { version } = JSON.parse(lines(join(modules, name, "package.json")));
    expect(read(to).split("\n")[0], `${to}: chạy node scripts/vendor-viewers.mjs`).toContain(` ${name} ${version} `);
  }
});

it("mọi đuôi của trình xem mã nguồn đều có cách tô màu", () => {
  const { extensions } = JSON.parse(read("savvy-code", "manifest.json"));
  expect(extensions.filter((ext) => !languageOf(ext))).toEqual([]);
});

it("tô màu không biến nội dung file thành thẻ HTML", () => {
  const code = document.createElement("pre");
  const text = `const a = "<img src=x onerror=1>"; // <script>1</script>`;
  highlight(code, text, "js");
  expect(code.textContent).toBe(text);
  expect(code.querySelectorAll(":not(span)")).toHaveLength(0);
  expect(code.querySelector(".hljs-keyword").textContent).toBe("const");
});

it("Markdown: tiêu đề, danh sách việc, bảng, khối code và phần khai báo đầu file", () => {
  const { main, codes } = draw("---\nname: x\n---\n# Chào **bạn**\n\n- [x] xong\n- chưa\n\n|a|b|\n|-|-:|\n|1|2 &amp; 3|\n\n```js\nlet a = 1 < 2;\n```\n");
  expect(main.querySelector("h1 strong").textContent).toBe("bạn");
  expect(main.querySelector("li.task input").checked).toBe(true);
  expect(main.querySelector("tbody td:last-child").textContent).toBe("2 & 3");
  expect(main.querySelector("tbody td:last-child").style.textAlign).toBe("right");
  expect(codes.map((c) => [c.lang, c.text])).toEqual([["yaml", "name: x"], ["js", "let a = 1 < 2;"]]);
});

it("Markdown: HTML trong file chỉ còn chữ, ảnh ngoài chỉ còn tên, link ngoài không bấm được", () => {
  const { main } = draw('<p align="center"><img src=x onerror=1>Giữa</p>\n\n<script>alert(1)</script>\n\na<br>b <b onclick=1>đậm</b> ![logo](logo.png) [web](https://a.vn) [js](javascript:alert(1))');
  expect(main.querySelectorAll("script, img, [onclick], [onerror], a[href]")).toHaveLength(0);
  expect(main.textContent).toContain("Giữa");
  expect(main.textContent).not.toContain("alert");
  expect(main.querySelector("br")).toBeTruthy();
  expect([...main.querySelectorAll(".picture")].map((p) => p.textContent)).toEqual(["x", "logo"]);
  expect(main.querySelector("a").title).toBe("https://a.vn");
});

it("Markdown: link mục lục cuộn tới đúng tiêu đề, kể cả tiêu đề trùng tên", () => {
  const { main } = draw("[đi](#cài-đặt-1)\n\n## Cài đặt\n\n## Cài đặt\n");
  const seen = [];
  main.querySelectorAll("h2").forEach((h, i) => (h.scrollIntoView = () => seen.push(i)));
  main.querySelector("a").click();
  expect(seen).toEqual([1]);
});

it("CSV: ngoặc kép, xuống dòng trong ô, và tự nhận dấu phân cách", () => {
  expect(readTable('tên,ghi chú\n"A, B","nói ""chào""\r\nxong"\r\nC,\n', { ext: "csv", cut: false })).toEqual({
    head: ["tên", "ghi chú"],
    rows: [["A, B", 'nói "chào"\r\nxong'], ["C", ""]],
    columns: 2,
    separator: ",",
  });
  for (const mark of [";", "\t", "|"]) expect(readTable(`a${mark}b\n1,5${mark}2,5\n`, { ext: "csv", cut: false }).rows).toEqual([["1,5", "2,5"]]);
  expect(readTable("sep=;\na;b\n", { ext: "csv", cut: false }).head).toEqual(["a", "b"]);
  expect(readTable("a,b\n1,2\n3,", { ext: "csv", cut: true }).rows).toEqual([["1", "2"]]);
  expect(readTable("", { ext: "csv", cut: false })).toEqual({ head: [], rows: [], columns: 0, separator: "," });
});

it("CSV: hiểu số viết kiểu Việt Nam và kiểu Mỹ", () => {
  expect(numbersIn(["1.234.567", "999", "1.234,5 ₫", ""])).toEqual([1234567, 999, 1234.5, undefined]);
  expect(numbersIn(["1,234", "999", "1,234.5"])).toEqual([1234, 999, 1234.5]);
  expect(numbersIn(["1,5", "2.25", "-3"])).toEqual([1.5, 2.25, -3]);
  expect(numbersIn(["1", "hai"])).toBeNull();
  expect(numbersIn(["", ""])).toBeNull();
});

it("CSV: sắp số theo giá trị, chữ theo tiếng Việt, ô trống luôn ở cuối", () => {
  const rows = [["10", "Đông"], ["", ""], ["9", "Dũng"], ["100", "An"]];
  expect(sortedOrder(rows, 0, false)).toEqual([2, 0, 3, 1]);
  expect(sortedOrder(rows, 0, true)).toEqual([3, 0, 2, 1]);
  expect(sortedOrder(rows, 1, false)).toEqual([3, 2, 0, 1]);
});

it("Font: 134 chữ có dấu, chữ thiếu là chữ đổi bề rộng theo font dự phòng", () => {
  expect(new Set(vietnamese).size).toBe(134);
  const context = { font: "", measureText: (letter) => ({ width: letter === "ộ" && context.font.includes("Consolas") ? 55 : 50 }) };
  expect(missingLetters(context, "x")).toEqual(["ộ"]);
});

it("CSV: số ba chữ số sau dấu, và file dấu chấm phẩy không có tiêu đề chữ", () => {
  expect(numbersIn(["0,125", "0,250", "2"])).toEqual([0.125, 0.25, 2]);
  expect(numbersIn(["1,234", "2"], ";")).toEqual([1.234, 2]);
  expect(numbersIn(["1.234", "12.500", "500"])).toEqual([1234, 12500, 500]);
  expect(numbersIn(["0.125", "1.500"])).toEqual([0.125, 1.5]);
  expect(readTable("1,5;2,5\n3,5;4,5\n", { ext: "csv", cut: false })).toMatchObject({ head: ["1,5", "2,5"], columns: 2 });
  expect(sortedOrder([["5"], ["$"], ["3"], ["1"]], 0, false)).toEqual([3, 2, 0, 1]);
});

it("tô màu: tên ngôn ngữ lạ không gây lỗi, chuỗi liền quá dài thì bỏ qua", () => {
  for (const name of ["constructor", "__proto__", "toString"]) expect(languageOf(name)).toBeUndefined();
  const code = document.createElement("pre");
  const start = performance.now();
  highlight(code, `let x = "${"a".repeat(200_000)}";`, "js");
  expect(code.childNodes).toHaveLength(0);
  expect(performance.now() - start).toBeLessThan(1000);
});

it("Markdown: khối HTML giữ chỗ xuống dòng, ô bảng và tên ảnh", () => {
  expect(draw("<p>Dòng 1<br>Dòng 2</p>").main.textContent).toBe("Dòng 1\nDòng 2");
  expect(draw("<table><tr><td>Tên</td><td>Giá</td></tr><tr><td>A</td><td>1</td></tr></table>").main.textContent).toMatch(/^Tên\s+Giá\nA\s+1$/);
  expect(draw('<p align="center"><img src="logo.png" alt="Logo"></p>').main.querySelector(".picture").textContent).toBe("Logo");
  const { main } = draw('Bấm <img src="save.png" alt="Lưu"> để ghi');
  expect(main.textContent).toBe("Bấm Lưu để ghi");
  expect(main.querySelector("img")).toBeNull();
});

it("Markdown: đường kẻ ngang ở đầu file không phải phần khai báo", () => {
  const { main, codes } = draw("---\n\n# Tiêu đề\n\nđoạn: văn\n\n---\n");
  expect(main.querySelector("h1").textContent).toBe("Tiêu đề");
  expect(codes).toEqual([]);
  const empty = draw("---\n---\n# A\n\n---\n").main;
  expect([empty.querySelector("h1").textContent, empty.querySelectorAll("pre").length]).toEqual(["A", 0]);
});
