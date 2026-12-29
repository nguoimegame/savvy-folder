// Trang vẫn đọc được khi tắt script: phần này chỉ thêm ô tìm thử, vạch so ảnh, phần thử theme và nút chép.
const $ = (s) => document.querySelector(s);

// Nét nền giống ui/src/decor/Backdrop.tsx.
const n = Math.round;
$(".lines path").setAttribute("d", Array.from({ length: 13 }, (_, i) => {
  const k = i * 26;
  return `M-60 ${520 + k}C${90 + k} ${n(470 + k * 0.6)} ${150 + k} ${n(690 + k * 0.3)} ${n(330 + k * 1.4)} 830M${880 - k}-20C${n(930 - k * 0.7)} ${n(70 + k * 0.5)} ${n(1080 - k * 0.3)} ${40 + k} 1230 ${130 + k}`;
}).join(""));

function svg(viewBox, ...paths) {
  const make = (tag, attrs) => {
    const el = document.createElementNS("http://www.w3.org/2000/svg", tag);
    for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
    return el;
  };
  const out = make("svg", { viewBox, "aria-hidden": "true" });
  out.append(...paths.map((p) => make("path", p)));
  return out;
}

const range = $(".split input");
const slide = () => $(".split").style.setProperty("--at", `${range.value}%`);
range.addEventListener("input", slide);
slide();

for (const row of document.querySelectorAll("tbody tr")) {
  const cells = [...row.querySelectorAll("td[data-v]")];
  const max = Math.max(...cells.map((c) => +c.dataset.v));
  for (const c of cells) c.style.setProperty("--w", c.dataset.v / max);
}

// Ô tìm thử: tên, thư mục, dung lượng (byte), số ngày từ lần sửa cuối.
const FILES = [
  ["Kế hoạch quý 1.md", "Dự án mẫu", 115, 1], ["Báo cáo doanh thu.xlsx", "Dự án mẫu", 47e4, 3], ["Hợp đồng.pdf", "Dự án mẫu", 12e5, 4],
  ["Ngân sách 2027.xlsx", "Dự án mẫu", 9e4, 5], ["Trình bày.pptx", "Dự án mẫu", 85e5, 6], ["Ghi chú họp.txt", "Dự án mẫu", 3e3, 8],
  ["Video giới thiệu.mp4", "Dự án mẫu", 61e6, 9], ["Bộ ảnh mùa hè.zip", "Ảnh sản phẩm", 48e6, 10], ["Ảnh bìa.psd", "Ảnh sản phẩm", 36e6, 12],
  ["Ghế gỗ.jpg", "Ảnh sản phẩm", 9e6, 13], ["Đèn bàn.jpg", "Ảnh sản phẩm", 7e6, 14], ["Kệ sách.jpg", "Ảnh sản phẩm", 6e6, 16],
  ["Bàn trà.jpg", "Ảnh sản phẩm", 5e6, 17], ["Mặt bằng tầng 1.dwg", "Bản vẽ", 22e6, 18], ["Mặt bằng tầng 2.dwg", "Bản vẽ", 17e6, 20],
  ["Phối cảnh.png", "Bản vẽ", 12e6, 21], ["Kế hoạch thi công.xlsx", "Bản vẽ", 2e6, 22], ["Kế hoạch 2025.docx", "Tài liệu cũ", 3e6, 23],
  ["Kế hoạch marketing.pptx", "Tài liệu cũ", 14e6, 25], ["Quay màn hình.mp4", "Tài liệu cũ", 4e7, 26], ["Hóa đơn.pdf", "Tài liệu cũ", 2e6, 27],
  ["Ke hoach nhan su.xlsx", "Tài liệu cũ", 1e6, 29],
].map(([name, dir, size, days]) => ({ name: name.normalize("NFC"), dir, size, days }));

// Mỗi ký tự ra đúng một ký tự, để vị trí khớp dùng lại được khi tô tên gốc.
const fold = (s) => [...s.normalize("NFC").toLowerCase()].map((c) => (c === "đ" ? "d" : c.normalize("NFD")[0])).join("");
const UNIT = { "": 1, b: 1, kb: 1e3, mb: 1e6, gb: 1e9 };
const SPAN = { day: 1, week: 7, month: 30, year: 365 };

// Một điều kiện; null khi gõ dở, giống app: bỏ qua thay vì báo lỗi.
function cond(term) {
  let m;
  if ((m = /^ext:(.*)$/.exec(term))) {
    const list = m[1].split(";").filter(Boolean);
    return list.length ? { test: (f) => list.includes(fold(f.name).split(".").pop()) } : null;
  }
  if (/^size:/.test(term)) {
    m = /^size:(>=?|<=?)(\d+(?:\.\d+)?)(b|kb|mb|gb)?$/.exec(term);
    if (!m) return null;
    const limit = m[2] * UNIT[m[3] ?? ""];
    return { test: (f) => ({ ">": f.size > limit, ">=": f.size >= limit, "<": f.size < limit, "<=": f.size <= limit })[m[1]] };
  }
  if (/^dm:/.test(term)) {
    m = /^dm:(\d+)(day|week|month|year)s?$/.exec(term);
    return m && { test: (f) => f.days <= m[1] * SPAN[m[2]] };
  }
  if (/[*?]/.test(term)) {
    const re = new RegExp(`^${term.replace(/[.+^${}()|[\]\\]/g, "\\$&").replace(/\*/g, ".*").replace(/\?/g, ".")}$`);
    return { test: (f) => re.test(fold(f.name)) };
  }
  return term ? { text: term, test: (f) => fold(f.name).includes(term) } : null;
}

// Dấu cách là "và"; "|" ghép với vế ngay trước nó.
function parse(query) {
  const groups = [];
  let join = false;
  for (const [token] of fold(query).matchAll(/\||!?"[^"]*"?|[^\s|]+/g)) {
    if (token === "|") { join = groups.length > 0; continue; }
    const not = token[0] === "!";
    const body = not ? token.slice(1) : token;
    const c = body[0] === '"' ? cond(body.replaceAll('"', "").replace(/[*?]/g, "")) : cond(body);
    if (!c) { join = false; continue; }
    const alt = { ...c, not };
    if (join) groups.at(-1).push(alt); else groups.push([alt]);
    join = false;
  }
  return groups;
}

function paint(name, texts) {
  const out = document.createElement("span");
  out.className = "name";
  const folded = fold(name);
  const hit = new Array(name.length).fill(false);
  for (const t of texts) for (let at = folded.indexOf(t); at >= 0; at = folded.indexOf(t, at + 1)) hit.fill(true, at, at + t.length);
  for (let i = 0; i < name.length; ) {
    let j = i;
    while (j < name.length && hit[j] === hit[i]) j++;
    const part = name.slice(i, j);
    if (hit[i]) out.append(Object.assign(document.createElement("mark"), { textContent: part }));
    else out.append(part);
    i = j;
  }
  return out;
}

const bytes = (b) => (b < 1e3 ? `${b} B` : b < 1e6 ? `${n(b / 1e3)} KB` : `${(b / 1e6).toLocaleString("vi", { maximumFractionDigits: 1 })} MB`);
const span = (className, textContent) => Object.assign(document.createElement("span"), { className, textContent });
const box = $("#q");
const tries = [...document.querySelectorAll(".tries button")];

// Biểu tượng theo loại file, màu lấy từ theme.
const KINDS = { doc: ["md", "txt", "pdf", "docx"], sheet: ["xlsx"], img: ["jpg", "png", "psd"], vid: ["mp4", "pptx"], folder: ["zip"] };
const SHAPES = {
  doc: "M4 1.8h5.2L12 4.6v9.6H4zM6 7.5h4M6 10.2h4", sheet: "M2.5 3h11v10h-11zM2.5 6.4h11M6.5 3v10", img: "M2 3h12v10H2zM4 11l3-3.6 2.2 2.2 1.4-1.3L13 11",
  vid: "M2 3h12v10H2zM6.8 5.8v4.4L10.4 8z", folder: "M1.8 3.2h4.4l1.5 1.7h6.5v7.9H1.8zM9.5 5v1.8M9.5 8.4v1.4", app: "M3 4.5 8 2l5 2.5v7L8 14l-5-2.5zM3 4.5 8 7l5-2.5M8 7v7",
};
function icon(name) {
  const ext = name.split(".").pop().toLowerCase();
  const kind = Object.keys(KINDS).find((k) => KINDS[k].includes(ext)) ?? "app";
  const out = svg("0 0 16 16", { d: SHAPES[kind] });
  out.style.color = `var(--${kind})`;
  return out;
}

function search() {
  const groups = parse(box.value);
  const texts = groups.flat().filter((a) => a.text && !a.not).map((a) => a.text);
  const found = FILES.filter((f) => groups.every((g) => g.some((a) => a.test(f) !== a.not)));
  $(".files").replaceChildren(...found.map((f) => {
    const li = document.createElement("li");
    li.append(icon(f.name), paint(f.name, texts), span("dir", f.dir), span("size", bytes(f.size)));
    return li;
  }));
  if (!found.length) $(".files").append(Object.assign(document.createElement("li"), { className: "none", textContent: "Không có file nào khớp. Thử bớt một điều kiện." }));
  $(".count").textContent = groups.length ? `${found.length} kết quả trong ${FILES.length} file` : `${FILES.length} file`;
  for (const b of tries) b.setAttribute("aria-pressed", b.dataset.q === box.value);
}
box.addEventListener("input", search);
for (const b of tries) b.addEventListener("click", () => { box.value = b.dataset.q; search(); });
$(".tries").hidden = false;
search();

if (navigator.clipboard) {
  for (const copy of document.querySelectorAll(".copy")) {
    const label = copy.textContent;
    copy.hidden = false;
    copy.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText($(copy.dataset.copy).textContent);
        copy.textContent = "Đã chép";
      } catch {
        copy.textContent = "Không chép được";
      }
      setTimeout(() => (copy.textContent = label), 2000);
    });
  }
}

// Thử theme: đổi biến màu của cả trang. Chưa chọn thì trang theo sáng/tối của máy.
const root = document.documentElement;
const reset = $(".reset button");
const themeColor = $('meta[name="theme-color"]');
const firstColor = themeColor.content;
const artOf = ({ art }) => {
  const paths = [];
  if (art.fill) paths.push({ d: art.fill, fill: "currentColor", stroke: "none", opacity: ".45" });
  paths.push({ d: art.line });
  if (art.dash) paths.push({ d: art.dash, "stroke-dasharray": "4 5" });
  const out = svg("0 0 480 40", ...paths);
  out.setAttribute("preserveAspectRatio", "xMaxYMid slice");
  return out;
};
const dark = matchMedia("(prefers-color-scheme: dark)");
const systemTheme = () => THEMES.find((t) => t.id === (dark.matches ? "dark" : "light"));

const swatches = THEMES.map((theme) => {
  const button = document.createElement("button");
  button.type = "button";
  for (const [k, v] of Object.entries(theme.tokens)) button.style.setProperty(`--${k}`, v);
  const top = span("sw-top", "");
  top.append(artOf(theme));
  const body = span("sw-body", "");
  body.append(...["folder", "doc", "img", "sheet"].map((k) => {
    const row = span("sw-row", "");
    row.style.setProperty("--dot", `var(--${k})`);
    return row;
  }));
  button.append(top, body, span("sw-name", theme.name));
  button.addEventListener("click", () => change(() => wear(theme), button));
  return button;
});

function wear(theme) {
  for (const k of Object.keys(THEMES[0].tokens)) root.style.removeProperty(`--${k}`);
  if (theme) {
    for (const [k, v] of Object.entries(theme.tokens)) root.style.setProperty(`--${k}`, v);
    root.dataset.theme = theme.mode;
  } else delete root.dataset.theme;
  const now = theme ?? systemTheme();
  swatches.forEach((b, i) => b.setAttribute("aria-pressed", THEMES[i] === now));
  reset.hidden = !theme;
  $(".demo-bar > svg")?.remove();
  $(".demo-bar").prepend(artOf(now));
  themeColor.content = theme ? getComputedStyle($(".hero")).backgroundColor : firstColor;
}

// Màu mới loang ra từ ô vừa bấm.
function change(apply, from) {
  if (!document.startViewTransition || matchMedia("(prefers-reduced-motion: reduce)").matches) return apply();
  const r = from.getBoundingClientRect();
  const [x, y] = [r.left + r.width / 2, r.top + r.height / 2];
  const far = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y));
  document.startViewTransition(apply).ready.then(() => {
    root.animate({ clipPath: [`circle(0 at ${x}px ${y}px)`, `circle(${far}px at ${x}px ${y}px)`] },
      { duration: 650, easing: "cubic-bezier(.16, 1, .3, 1)", pseudoElement: "::view-transition-new(root)" });
  }).catch(() => {});
}

$(".swatches").append(...swatches);
$(".themes").hidden = false;
reset.addEventListener("click", () => change(() => { wear(null); swatches.find((b) => b.ariaPressed === "true").focus({ preventScroll: true }); }, reset));
dark.addEventListener("change", () => { if (!root.dataset.theme) wear(null); });
wear(null);
