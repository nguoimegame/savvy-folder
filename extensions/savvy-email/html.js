// Rebuilds untrusted HTML via the DOM, keeping only presentation tags. Shared by Email and Ebook.

const KEEP = new Set(
  "a abbr b blockquote br caption center cite code dd del div dl dt em figcaption figure h1 h2 h3 h4 h5 h6 hr i ins kbd li mark ol p pre q rp rt ruby s section small span strong sub sup table tbody td tfoot th thead tr u ul".split(" "),
);
const DROP = new Set("script style head title template iframe frame object embed noscript select textarea button audio video math".split(" "));
const HIDDEN = /display\s*:\s*none|visibility\s*:\s*hidden/i;

/**
 * Clean copy of `root`'s children. The only attributes kept are table cell column and row spans.
 * `image(src, alt)` returns a replacement element for images, or `null`; `link(a, href)` attaches
 * the action for links. `anchors` maps source `id` values to rebuilt elements.
 */
export function cleanHtml(root, { image, link }) {
  const anchors = new Map();
  const copy = (from, to) => {
    for (const node of from.childNodes) {
      if (node.nodeType === Node.TEXT_NODE || node.nodeType === Node.CDATA_SECTION_NODE) {
        to.append(node.data);
        continue;
      }
      if (node.nodeType !== Node.ELEMENT_NODE) continue;
      const tag = node.localName.toLowerCase();
      if (DROP.has(tag) || HIDDEN.test(node.getAttribute("style") ?? "")) continue;
      if (tag === "img" || tag === "image") {
        const src = node.getAttribute("src") ?? node.getAttribute("href") ?? node.getAttribute("xlink:href") ?? "";
        const picture = image(src, node.getAttribute("alt") ?? "");
        if (picture) to.append(picture);
        continue;
      }
      let target = to;
      if (KEEP.has(tag)) {
        target = document.createElement(tag);
        for (const name of ["colspan", "rowspan"]) {
          const span = Number(node.getAttribute(name));
          if (Number.isInteger(span) && span > 1 && span <= 1000) target.setAttribute(name, String(span));
        }
        if (tag === "a" && node.getAttribute("href")) link(target, node.getAttribute("href"));
        to.append(target);
      }
      const id = node.getAttribute("id") ?? (tag === "a" ? node.getAttribute("name") : null);
      if (id) {
        // If a stripped tag has an `id`, place an empty anchor in its stead.
        if (target === to) to.append((target = document.createElement("span")));
        anchors.set(id, target);
      }
      copy(node, KEEP.has(tag) ? target : to);
    }
  };
  const node = document.createDocumentFragment();
  copy(root, node);
  return { node, anchors };
}
