// Build Markdown via the DOM. No HTML string concatenation: all text from the file goes through
// text nodes.
import { lexer } from "./vendor/marked.esm.js";

const parse = (html) => new DOMParser().parseFromString(html, "text/html");
const decode = (text) => text.replace(/&(#\w+|\w+);/g, (entity) => parse(entity).documentElement.textContent || entity);

const BLOCK = /^(address|article|aside|blockquote|center|dd|details|div|dl|dt|figcaption|figure|footer|h[1-6]|header|hr|li|main|nav|ol|p|pre|section|summary|table|tbody|thead|tr|ul)$/;

/** Text and images from raw HTML in the file; all other tags are dropped, one block per line. */
function plain(html, image) {
  const parts = [""];
  const say = (text) => (parts[parts.length - 1] += text);
  const walk = (node) => {
    for (const child of node.childNodes) {
      if (child.nodeType === Node.TEXT_NODE) say(child.data.replace(/\s+/g, " "));
      if (child.nodeType !== Node.ELEMENT_NODE) continue;
      const tag = child.localName;
      if (tag === "script" || tag === "style") continue;
      if (tag === "img") {
        parts.push(image({ href: child.getAttribute("src") ?? "", text: child.getAttribute("alt") ?? "" }), "");
        continue;
      }
      const edge = tag === "br" || BLOCK.test(tag) ? "\n" : "";
      say(edge);
      walk(child);
      say(tag === "td" || tag === "th" ? "  " : tag === "br" ? "" : edge);
    }
  };
  walk(parse(html).body);
  const last = parts.length - 1;
  const tidy = parts.map((part, i) => {
    if (typeof part !== "string") return part;
    const text = part.replace(/\s*\n\s*/g, "\n");
    return i === 0 && i === last ? text.trim() : i === 0 ? text.trimStart() : i === last ? text.trimEnd() : text;
  });
  return tidy.filter((part) => part !== "");
}

const slug = (text) => text.trim().toLowerCase().replace(/[^\p{L}\p{M}\p{N}\s_-]/gu, "").replace(/\s/g, "-");

/** Returns the rendered content and code blocks awaiting syntax highlighting. */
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
      // The sandbox frame cannot open external pages: only show the URL.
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
        // keep malformed percent-encoded names as-is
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
        if (/^<br\b/i.test(token.raw)) return make("br");
        if (!token.block && !/^<img\b/i.test(token.raw)) return null;
        const parts = plain(token.raw, image);
        if (!parts.length) return null;
        const element = make(token.block ? "p" : "span");
        element.className = "html";
        element.append(...parts);
        return element;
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
  // Front matter between two `---` lines at the top of the file (Jekyll, Obsidian, SKILL.md).
  const text = source.replace(/^\ufeff/, "").replace(/\r\n?/g, "\n");
  // The first line must match `key:`; otherwise `---` is a horizontal rule.
  const front = /^---[ \t]*\n(?:\s*?([\p{L}\w"'-][^\n:]*:(?:[ \t][^\n]*)?\n(?:[\s\S]*?\n)?))?---[ \t]*(?:\n|$)/u.exec(text);
  if (front?.[1]) node.append(codeBlock(front[1].trimEnd(), "yaml"));
  fill(node, lexer(front ? text.slice(front[0].length) : text));
  return { node, codes };
}
