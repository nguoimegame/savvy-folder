// EPUB structure: chapter order, table of contents, book title.

const text = (bytes) => new TextDecoder(bytes[0] === 0xff && bytes[1] === 0xfe ? "utf-16le" : "utf-8").decode(bytes);
const all = (root, name) => [...root.getElementsByTagNameNS("*", name)];

const VOID = /^(area|base|br|col|embed|hr|img|input|link|meta|param|source|track|wbr)$/i;

export function parseXml(bytes) {
  const source = text(bytes);
  const page = new DOMParser().parseFromString(source, "application/xhtml+xml");
  if (!page.getElementsByTagName("parsererror").length) return page;
  // Many books have malformed XHTML: re-parse as HTML, which ignores errors. HTML does not
  // understand self-closing tags: `<title/>` treats the rest of the document as the page title, so
  // expand self-closing tags first.
  const closed = source.replace(/<([a-z][\w:.-]*)((?:\s[^<>]*)?)\/>/gi, (tag, name, rest) => (VOID.test(name) ? tag : `<${name}${rest}></${name}>`));
  return new DOMParser().parseFromString(closed, "text/html");
}

/** In-book path of `href` written in file `base`, including any # fragment. */
export function locate(base, href) {
  const [path, fragment = ""] = href.split("#");
  const decode = (value) => {
    try {
      return decodeURIComponent(value);
    } catch {
      return value;
    }
  };
  if (!path) return { path: base, fragment: decode(fragment) };
  const parts = path.startsWith("/") ? [] : base.split("/").slice(0, -1);
  for (const part of decode(path).split("/")) {
    if (part === "..") parts.pop();
    else if (part && part !== ".") parts.push(part);
  }
  return { path: parts.join("/"), fragment: decode(fragment) };
}

function fromNav(page, base) {
  const navs = all(page, "nav");
  const nav = navs.find((n) => (n.getAttribute("epub:type") ?? n.getAttributeNS("http://www.idpf.org/2007/ops", "type")) === "toc") ?? navs[0];
  if (!nav) return [];
  return all(nav, "a").map((a) => {
    let depth = 0;
    for (let up = a.parentNode; up && up !== nav; up = up.parentNode) if (up.localName === "ol") depth++;
    return { label: a.textContent.trim(), depth: Math.max(0, depth - 1), ...locate(base, a.getAttribute("href") ?? "") };
  });
}

function fromNcx(page, base) {
  return all(page, "navPoint").map((point) => {
    let depth = 0;
    for (let up = point.parentNode; up; up = up.parentNode) if (up.localName === "navPoint") depth++;
    const [label, content] = [all(point, "text")[0], all(point, "content")[0]];
    return { label: label?.textContent.trim() ?? "", depth, ...locate(base, content?.getAttribute("src") ?? "") };
  });
}

/** `file(name)` returns the bytes of an entry in the book, or `null`. */
export async function readBook(file) {
  const broken = new Error("Sách này bị hỏng hoặc không phải EPUB.");
  const container = await file("META-INF/container.xml");
  const opfPath = container && all(parseXml(container), "rootfile")[0]?.getAttribute("full-path");
  const opfBytes = opfPath && (await file(opfPath));
  if (!opfBytes) throw broken;
  const opf = parseXml(opfBytes);
  const items = new Map(
    all(opf, "item").map((item) => [
      item.getAttribute("id"),
      { ...locate(opfPath, item.getAttribute("href") ?? ""), type: item.getAttribute("media-type") ?? "", properties: item.getAttribute("properties") ?? "" },
    ]),
  );
  // Skip duplicate chapters: the Next button looks up by filename and would loop.
  const spine = [...new Set(all(opf, "itemref").map((ref) => items.get(ref.getAttribute("idref"))?.path).filter(Boolean))];
  if (!spine.length) throw broken;

  // DRM-protected books encrypt entire chapters; font-only encryption is still readable.
  const locks = await file("META-INF/encryption.xml");
  if (locks) {
    const locked = all(parseXml(locks), "CipherReference").map((ref) => locate("", ref.getAttribute("URI") ?? "").path);
    if (locked.some((path) => spine.includes(path))) throw new Error("Sách này có khóa bản quyền nên không xem được.");
  }

  const nav = [...items.values()].find((item) => item.properties.split(/\s+/).includes("nav"));
  const ncx = items.get(all(opf, "spine")[0]?.getAttribute("toc")) ?? [...items.values()].find((item) => item.type === "application/x-dtbncx+xml");
  let toc = [];
  for (const [item, parse] of [[nav, fromNav], [ncx, fromNcx]]) {
    if (toc.length || !item) continue;
    const bytes = await file(item.path);
    if (bytes) toc = parse(parseXml(bytes), item.path).filter((entry) => entry.label && spine.includes(entry.path));
  }
  const types = new Map([...items.values()].map((item) => [item.path, item.type]));
  return { title: all(opf, "title")[0]?.textContent.trim() ?? "", creator: all(opf, "creator").map((c) => c.textContent.trim()).join(", "), spine, toc, types };
}
