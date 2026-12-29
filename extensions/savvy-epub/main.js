import { sfeViewer } from "/_sdk/sfe-viewer.js";
import { cleanHtml } from "../savvy-email/html.js";
import { locate, parseXml, readBook } from "./book.js";
import { openZip } from "./zip.js";

const words = {
  vi: { back: "Chương trước", next: "Chương sau", list: "Mục lục", part: (n) => `Phần ${n}`, missing: "Không đọc được chương này." },
  en: { back: "Previous chapter", next: "Next chapter", list: "Contents", part: (n) => `Part ${n}`, missing: "This chapter cannot be read." },
};
const [back, next, list, main, article] = ["#back", "#next", "select", "main", "article"].map((s) => document.querySelector(s));

sfeViewer({
  async open(file, ctx) {
    const say = words[ctx.lang] ?? words.vi;
    const entry = await openZip(ctx.read, file.size);
    const book = await readBook(entry);
    const { spine, types } = book;
    const toc = book.toc.length ? book.toc : spine.map((path, i) => ({ label: say.part(i + 1), depth: 0, path, fragment: "" }));
    for (const [button, label] of [[back, say.back], [next, say.next]]) button.title = button.ariaLabel = label;
    list.ariaLabel = say.list;
    list.title = [book.title, book.creator].filter(Boolean).join(" · ");
    list.append(...toc.map(({ label, depth }, i) => new Option("\u00a0\u00a0".repeat(depth) + label, String(i))));

    let current = -1;
    let turn = 0;
    let urls = [];

    async function go(path, fragment = "") {
      const index = spine.indexOf(path);
      if (index < 0) return;
      const mine = ++turn;
      const pictures = [];
      let content;
      try {
        const page = parseXml((await entry(path)) ?? new Uint8Array());
        content = cleanHtml(page.body ?? page.getElementsByTagNameNS("*", "body")[0] ?? page.documentElement, {
          image(src, alt) {
            const img = document.createElement("img");
            img.alt = alt;
            pictures.push([img, locate(path, src).path]);
            return img;
          },
          link(a, href) {
            if (/^[a-z][a-z\d+.-]*:/i.test(href)) return void (a.title = href);
            const to = locate(path, href);
            a.href = "#";
            a.addEventListener("click", (e) => {
              e.preventDefault();
              go(to.path, to.fragment);
            });
          },
        });
      } catch {
        content = { node: say.missing, anchors: new Map() };
      }
      if (mine !== turn) return;
      urls.forEach((url) => URL.revokeObjectURL(url));
      urls = [];
      current = index;
      article.replaceChildren(content.node);
      back.disabled = index === 0;
      next.disabled = index === spine.length - 1;
      // Mục lục có thể có nhiều mục trong một chương, hoặc chương không có mục nào: chọn mục gần nhất phía trước.
      let mark = toc.findIndex((t) => t.path === path && t.fragment === fragment);
      if (mark < 0) mark = toc.findLastIndex((t) => spine.indexOf(t.path) < index || (t.path === path && !fragment));
      list.selectedIndex = mark;
      main.scrollTop = 0;
      content.anchors.get(fragment)?.scrollIntoView();
      for (const [img, name] of pictures) {
        const bytes = await entry(name).catch(() => null);
        if (mine !== turn) return;
        if (!bytes) continue;
        const url = URL.createObjectURL(new Blob([bytes], { type: types.get(name) ?? "" }));
        urls.push(url);
        img.src = url;
      }
      // Ảnh hiện ra làm trang dài thêm: về lại đúng chỗ.
      if (fragment) await Promise.allSettled(pictures.map(([img]) => img.decode()));
      if (fragment && mine === turn) content.anchors.get(fragment)?.scrollIntoView();
    }

    back.addEventListener("click", () => go(spine[current - 1]));
    next.addEventListener("click", () => go(spine[current + 1]));
    list.addEventListener("change", () => go(toc[list.selectedIndex].path, toc[list.selectedIndex].fragment));
    await go(spine[0]);
  },
});
