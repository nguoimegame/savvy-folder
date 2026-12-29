import { decodeText, sfeViewer } from "/_sdk/sfe-viewer.js";
import { parseJson, parseLines } from "./parse.js";

/** Số con tối đa vẽ mỗi lần khi mở một nút hoặc bấm "+N". */
const PAGE = 200;
/** Số dòng ước lượng tự mở sẵn lúc mới nạp file. */
const INITIAL_LINES = 200;
/** Độ dài tối đa hiển thị trực tiếp cho giá trị chuỗi. */
const MAX_STRING = 500;
/** Số ký tự đầu của chuỗi dài đặt vào tooltip. */
const MAX_TITLE = 2000;

/** Cắt chuỗi mà không tách đôi cặp surrogate UTF-16. */
function sliceSafe(text, limit) {
  if (text.length <= limit) return text;
  const last = text.charCodeAt(limit - 1);
  return text.slice(0, last >= 0xd800 && last <= 0xdbff ? limit - 1 : limit);
}

function span(className, text) {
  const element = document.createElement("span");
  element.className = className;
  element.textContent = text;
  return element;
}

/** Khóa rỗng hoặc có ký tự điều khiển thì bọc ngoặc kép cho dễ nhìn. */
function formatKey(key) {
  return key === "" || /[\x00-\x1f]/.test(key) ? JSON.stringify(key) : key;
}

function appendLabel(parent, label, isIndex) {
  if (label === null) return;
  parent.append(span(isIndex ? "index" : "key", isIndex ? label : formatKey(label)), document.createTextNode(": "));
}

/** Tạo phần tử cho một nút JSON; nút object/array chỉ dựng con khi mở lần đầu. */
function buildNode(node, label, isIndex, containers) {
  if (node.type !== "object" && node.type !== "array") {
    const row = document.createElement("div");
    row.className = "row";
    appendLabel(row, label, isIndex);
    if (node.type === "string") {
      const truncated = node.value.length > MAX_STRING;
      const shown = truncated ? JSON.stringify(`${sliceSafe(node.value, MAX_STRING)}…`) : JSON.stringify(node.value);
      const value = span("string", shown);
      if (truncated) value.title = sliceSafe(node.value, MAX_TITLE);
      row.append(value);
    } else {
      const text = node.type === "number" ? node.text : node.type === "boolean" ? String(node.value) : "null";
      row.append(span("primitive", text));
    }
    return row;
  }

  const isObject = node.type === "object";
  const total = isObject ? node.entries.length : node.items.length;
  const details = document.createElement("details");
  const summary = document.createElement("summary");
  appendLabel(summary, label, isIndex);
  summary.append(span("count", isObject ? `{${total}}` : `[${total}]`));
  details.append(summary);

  let rendered = 0;
  let body = null;
  let moreBtn = null;

  function renderBatch() {
    if (rendered >= total) return [];
    if (!body) {
      body = document.createElement("div");
      body.className = "children";
      details.append(body);
    }
    const end = Math.min(rendered + PAGE, total);
    const fragment = document.createDocumentFragment();
    const openedChildren = [];
    for (let index = rendered; index < end; index++) {
      const child = isObject
        ? buildNode(node.entries[index][1], node.entries[index][0], false, containers)
        : buildNode(node.items[index], String(index), true, containers);
      fragment.append(child);
      const entry = containers.get(child);
      if (entry && entry.total > 0) openedChildren.push(entry);
    }
    rendered = end;

    if (!moreBtn && rendered < total) {
      moreBtn = document.createElement("button");
      moreBtn.type = "button";
      moreBtn.className = "more";
      moreBtn.addEventListener("click", () => renderBatch());
      body.append(moreBtn);
    }
    if (moreBtn) {
      moreBtn.before(fragment);
      if (rendered < total) {
        moreBtn.textContent = `+${total - rendered}`;
      } else {
        moreBtn.remove();
        moreBtn = null;
      }
    } else {
      body.append(fragment);
    }
    return openedChildren;
  }

  details.addEventListener("toggle", () => {
    if (details.open && rendered === 0 && total > 0) renderBatch();
  });

  containers.set(details, {
    total,
    expand() {
      details.open = true;
      return rendered === 0 && total > 0 ? renderBatch() : [];
    },
  });
  return details;
}

/** Tự mở các tầng từ ngoài vào tới khoảng 200 dòng, luôn mở tầng gốc. */
function autoExpand(rootElement, containers) {
  const rootEntry = containers.get(rootElement);
  if (!rootEntry) return;
  const queue = [rootEntry];
  let head = 0;
  let visible = 1;
  let isRoot = true;

  while (head < queue.length) {
    if (!isRoot && visible >= INITIAL_LINES) break;
    const entry = queue[head++];
    isRoot = false;
    const children = entry.expand();
    visible += Math.min(entry.total, PAGE) + (entry.total > PAGE ? 1 : 0);
    for (const child of children) queue.push(child);
  }
}

function showError(main, text, error, lang) {
  const banner = document.createElement("p");
  banner.className = "error";
  banner.textContent =
    lang === "vi"
      ? `Lỗi JSON ở dòng ${error.line}, cột ${error.column}.`
      : `JSON error at line ${error.line}, column ${error.column}.`;
  const raw = document.createElement("pre");
  raw.textContent = text;
  main.replaceChildren(banner, raw);
}

sfeViewer({
  async open(file, ctx) {
    const bytes = await ctx.readAll();
    const cut = bytes.length < file.size;
    const text = decodeText(bytes, cut);
    const ext = file.ext.toLowerCase();
    const { value, error } = ext === "jsonl" || ext === "ndjson" ? parseLines(text, { cut }) : parseJson(text, { cut });
    const main = document.querySelector("main");
    if (error) {
      showError(main, text, error, ctx.lang);
      return;
    }
    if (!value) return;
    const containers = new WeakMap();
    const rootElement = buildNode(value, null, false, containers);
    main.replaceChildren(rootElement);
    autoExpand(rootElement, containers);
  },
});
