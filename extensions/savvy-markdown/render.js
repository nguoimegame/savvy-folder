// Dựng Markdown bằng DOM. Không ghép chuỗi HTML: mọi chữ trong file đi qua text node.
import { lexer } from "./vendor/marked.esm.js";

const parse = (html) => new DOMParser().parseFromString(html, "text/html");
const decode = (text) => text.replace(/&(#\w+|\w+);/g, (entity) => parse(entity).documentElement.textContent || entity);

/** Chữ nằm trong một đoạn HTML viết thẳng trong file; thẻ của nó bị bỏ. */
function plain(html) {
  const page = parse(html);
  for (const element of page.querySelectorAll("script, style")) element.remove();
  return page.documentElement.textContent.trim();
}

const slug = (text) => text.trim().toLowerCase().replace(/[^\p{L}\p{M}\p{N}\s_-]/gu, "").replace(/\s/g, "-");

/** Trả về nội dung đã dựng và các khối code chờ tô màu. */
export function render(source) {
  const codes = [];
  const headings = new Map();

  function make(tag, tokens) {
    const element = document.createElement(tag);
    if (tokens) fill(element, tokens);
    return element;
  }
  function fill(parent, tokens) {
    for (const token of tokens) {
      const child = build(token);
      if (child) parent.append(child);
    }
  }
  function codeBlock(text, lang) {
    const pre = make("pre");
    const code = make("code");
    code.textContent = text;
    pre.append(code);
    if (lang) codes.push({ element: code, text, lang });
    return pre;
  }
  function link({ href, tokens }) {
    const a = make("a", tokens);
    if (!href.startsWith("#")) {
      // Khung cách ly không mở được trang ngoài: chỉ cho xem địa chỉ.
      a.title = href;
      return a;
    }
    a.href = href;
    a.addEventListener("click", (e) => {
      e.preventDefault();
      let name = href.slice(1);
      try {
        name = decodeURIComponent(name);
      } catch {
        // giữ nguyên tên viết sai mã %
      }
      headings.get(name.toLowerCase())?.scrollIntoView();
    });
    return a;
  }
  function image({ href, text }) {
    const inside = /^data:image\//i.test(href);
    const element = make(inside ? "img" : "span");
    if (inside) Object.assign(element, { src: href, alt: text });
    else Object.assign(element, { className: "picture", textContent: text || href, title: href });
    return element;
  }
  function list(token) {
    const element = make(token.ordered ? "ol" : "ul");
    if (token.ordered && token.start !== 1) element.start = token.start;
    for (const item of token.items) {
      const li = make("li", item.tokens);
      if (item.task) li.className = "task";
      element.append(li);
    }
    return element;
  }
  function table(token) {
    const row = (cells, tag) => {
      const tr = make("tr");
      for (const cell of cells) {
        const element = make(tag, cell.tokens);
        if (cell.align) element.style.textAlign = cell.align;
        tr.append(element);
      }
      return tr;
    };
    const wrap = make("div");
    const element = make("table");
    const [head, body] = [make("thead"), make("tbody")];
    head.append(row(token.header, "th"));
    body.append(...token.rows.map((cells) => row(cells, "td")));
    element.append(head, body);
    wrap.className = "table";
    wrap.append(element);
    return wrap;
  }
  function heading(token) {
    const element = make(`h${token.depth}`, token.tokens);
    const base = slug(element.textContent);
    let name = base;
    for (let n = 1; headings.has(name); n++) name = `${base}-${n}`;
    headings.set(name, element);
    return element;
  }

  function build(token) {
    switch (token.type) {
      case "space":
      case "def":
        return null;
      case "heading":
        return heading(token);
      case "paragraph":
        return make("p", token.tokens);
      case "blockquote":
      case "strong":
      case "em":
      case "del":
        return make(token.type, token.tokens);
      case "hr":
      case "br":
        return make(token.type);
      case "code":
        return codeBlock(token.text, token.lang?.split(/[\s,{]/)[0].toLowerCase());
      case "codespan": {
        const element = make("code");
        element.textContent = token.text;
        return element;
      }
      case "list":
        return list(token);
      case "checkbox": {
        const box = make("input");
        Object.assign(box, { type: "checkbox", checked: token.checked, disabled: true });
        return box;
      }
      case "table":
        return table(token);
      case "link":
        return link(token);
      case "image":
        return image(token);
      case "html": {
        if (!token.block) return /^<br\b/i.test(token.raw) ? make("br") : null;
        const text = plain(token.raw);
        if (!text) return null;
        const p = make("p");
        p.textContent = text;
        return p;
      }
      case "escape":
        return document.createTextNode(token.text);
      default: {
        if (!token.tokens) return document.createTextNode(decode(token.text ?? token.raw));
        const part = document.createDocumentFragment();
        fill(part, token.tokens);
        return part;
      }
    }
  }

  const node = document.createDocumentFragment();
  // Phần khai báo giữa hai dòng `---` ở đầu file (Jekyll, Obsidian, SKILL.md).
  const text = source.replace(/^\ufeff/, "").replace(/\r\n?/g, "\n");
  const front = /^---\n([\s\S]*?)\n---(?:\n|$)/.exec(text);
  if (front) node.append(codeBlock(front[1], "yaml"));
  fill(node, lexer(front ? text.slice(front[0].length) : text));
  return { node, codes };
}
