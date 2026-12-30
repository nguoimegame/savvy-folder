// The page stays readable without JS: this only adds the demo search, image comparison slider,
// theme preview, and copy buttons.
const $ = (s) => document.querySelector(s);
// Localized strings for the page, injected by scripts/build-site.mjs.
const WORDS = JSON.parse($("#words").textContent);
const fill = (s, values) => s.replace(/\{(\w+)\}/g, (_, k) => values[k]);

// Backdrop pattern matching ui/src/decor/Backdrop.tsx.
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

// Motion that explains something, played once when it comes into view. `prepare` returns paused
// animations as soon as an element's edge appears, so nothing flashes; they play once most of it is
// visible. Without support, or with reduced motion, the finished state simply stays.
const calm = matchMedia("(prefers-reduced-motion: reduce)");
function onView(elements, prepare) {
  if (calm.matches || !window.IntersectionObserver) return;
  const ready = new Map();
  const watch = new IntersectionObserver((entries) => {
    for (const { target, isIntersecting, intersectionRatio } of entries) {
      if (isIntersecting && !ready.has(target)) ready.set(target, prepare(target));
      if (!ready.has(target)) continue;
      if (isIntersecting && intersectionRatio < 0.6) continue;
      for (const a of ready.get(target)) isIntersecting ? a.play() : a.finish();
      watch.unobserve(target);
    }
  }, { threshold: [0, 0.6] });
  for (const el of elements) watch.observe(el);
}
const paused = (el, frames, options) => {
  const a = el.animate(frames, { fill: "backwards", ...options });
  a.pause();
  return a;
};

// The light/dark line swings once to show it can be dragged; grabbing it stops the swing.
const split = $(".split");
onView([split], () => [paused(split, { "--at": ["62%", "42%", "62%"] }, { duration: 1500, delay: 350, easing: "cubic-bezier(.45, 0, .2, 1)" })]);
for (const type of ["pointerdown", "keydown", "input"]) range.addEventListener(type, () => split.getAnimations().forEach((a) => a.cancel()));

for (const row of document.querySelectorAll("tbody tr")) {
  const cells = [...row.querySelectorAll("td[data-v]")];
  const max = Math.max(...cells.map((c) => +c.dataset.v));
  for (const c of cells) c.style.setProperty("--w", c.dataset.v / max);
}
// Speed bars race: both start together and grow at the same rate, so the faster app really finishes
// first. The last row is memory, not time, and stays still.
onView([...document.querySelectorAll(".bench tbody tr:not(:last-child)")], (row) => [...row.querySelectorAll("td[data-v]")].map((c) =>
  paused(c, { scale: ["0 1", "1 1"] }, { duration: 1400 * c.style.getPropertyValue("--w"), easing: "linear", pseudoElement: "::before" })));

// Demo search box: name, folder, size (bytes), days since last modified.
const FILES = WORDS.files.map(([name, dir, size, days]) => ({ name: name.normalize("NFC"), dir, size, days }));

// Each character maps to exactly one character so match indices can highlight the original name.
const fold = (s) => [...s.normalize("NFC").toLowerCase()].map((c) => (c === "đ" ? "d" : c.normalize("NFD")[0])).join("");
const UNIT = { "": 1, b: 1, kb: 1e3, mb: 1e6, gb: 1e9 };
const SPAN = { day: 1, week: 7, month: 30, year: 365 };

// Single filter clause; null while typing an incomplete token, matching the app (ignore, don't
// error).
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

// Space means "and"; "|" binds to the term immediately before it.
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

const number = new Intl.NumberFormat(WORDS.number, { maximumFractionDigits: 1 });
const bytes = (b) => (b < 1e3 ? `\u2066${b} B\u2069` : b < 1e6 ? `${number.format(n(b / 1e3))} ${WORDS.kb}` : `${number.format(b / 1e6)} ${WORDS.mb}`);
const span = (className, textContent) => Object.assign(document.createElement("span"), { className, textContent });
const box = $("#q");
const tries = [...document.querySelectorAll(".find .tries button")];

// Icons by file type, colored from the active theme.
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
  if (!found.length) $(".files").append(Object.assign(document.createElement("li"), { className: "none", textContent: WORDS.none }));
  $(".count").textContent = fill(groups.length ? WORDS.count : WORDS.all, { n: found.length, m: FILES.length });
  for (const b of tries) b.setAttribute("aria-pressed", b.dataset.q === box.value);
}
box.addEventListener("input", search);
for (const b of tries) b.addEventListener("click", () => { box.value = b.dataset.q; search(); });
$(".find .tries").hidden = false;
search();

// Demo batch rename, same rules as ui/src/ops/renamePlan.ts: {name}, {date}, {n} with more n's for
// zero padding; the extension never changes.
const pattern = $("#mau");
const patterns = [...document.querySelectorAll(".ren .tries button")];
function rename() {
  const names = WORDS.photos.map(([old, date], i) => {
    const dot = old.lastIndexOf(".");
    const stem = pattern.value.replace(/\{(name|date|n+)\}/g, (_, k) => (k === "name" ? old.slice(0, dot) : k === "date" ? date : String(i + 1).padStart(k.length, "0")));
    return stem.trim() && stem + old.slice(dot);
  });
  const problem = names.some((x) => !x) ? WORDS.empty
    : names.some((x) => /[\\/:*?"<>|]/.test(x)) ? WORDS.bad
    : new Set(names.map((x) => x.toLowerCase())).size < names.length ? WORDS.same : "";
  $(".oops").textContent = problem;
  pattern.setAttribute("aria-invalid", !!problem);
  $(".renames").classList.toggle("stale", !!problem);
  if (!problem) document.querySelectorAll(".renames .new").forEach((el, i) => (el.textContent = names[i]));
  for (const b of patterns) b.setAttribute("aria-pressed", b.dataset.q === pattern.value);
}
pattern.addEventListener("input", rename);
// New names are written in row after row. Only for whole-list changes: while
// typing, names update at once.
const wipes = () => [...document.querySelectorAll(".renames li")].map((li, i) => {
  const name = li.querySelector(".new");
  return paused(name, { clipPath: name.closest('[dir="rtl"]') ? ["inset(0 0 0 100%)", "inset(0)"] : ["inset(0 100% 0 0)", "inset(0)"] }, { duration: 420, delay: i * 70, easing: "cubic-bezier(.16, 1, .3, 1)" });
});
const stopWipes = () => document.querySelectorAll(".renames .new").forEach((el) => el.getAnimations().forEach((a) => a.cancel()));
pattern.addEventListener("input", stopWipes);
for (const b of patterns) b.addEventListener("click", () => {
  if (pattern.value === b.dataset.q) return;
  pattern.value = b.dataset.q;
  rename();
  stopWipes();
  if (!calm.matches) wipes().forEach((a) => a.play());
});
$(".ren .tries").hidden = false;
rename();
onView([$(".renames")], wipes);

if (navigator.clipboard) {
  for (const copy of document.querySelectorAll(".copy")) {
    const label = copy.textContent;
    copy.hidden = false;
    copy.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText($(copy.dataset.copy).textContent);
        copy.textContent = WORDS.copied;
      } catch {
        copy.textContent = WORDS.fail;
      }
      setTimeout(() => (copy.textContent = label), 2000);
    });
  }
}

// Language picker: close the menu on outside click or Esc.
const langs = $(".langs");
document.addEventListener("click", (e) => { if (!langs.contains(e.target)) langs.open = false; });
langs.addEventListener("keydown", (e) => {
  if (e.key !== "Escape" || !langs.open) return;
  langs.open = false;
  langs.querySelector("summary").focus();
});

// If the browser's languages exclude the page language, suggest their language instead of
// auto-redirecting. Skip if they already chose or dismissed it.
const CHOSE = "savvy-lang";
const chose = () => { try { return localStorage.getItem(CHOSE); } catch { return null; } };
const choose = () => { try { localStorage.setItem(CHOSE, "1"); } catch { /* if the browser blocks storage, prompt again next time */ } };
const tongue = (tag) => tag.toLowerCase().split("-")[0];
for (const a of langs.querySelectorAll("a")) a.addEventListener("click", choose);

function offer() {
  const here = tongue(document.documentElement.lang);
  const reads = navigator.languages.map(tongue);
  const want = reads.find((t) => WORDS.offers.some((o) => tongue(o.tag) === t));
  if (!want || reads.includes(here) || chose()) return;
  const { tag, dir, href, text } = WORDS.offers.find((o) => tongue(o.tag) === want);
  const bar = Object.assign(document.createElement("div"), { className: "offer" });
  const link = Object.assign(document.createElement("a"), { href, lang: tag, hreflang: tag, dir, textContent: text });
  link.addEventListener("click", choose);
  const close = Object.assign(document.createElement("button"), { type: "button", ariaLabel: WORDS.close });
  close.append(svg("0 0 16 16", { d: "M4 4l8 8M12 4l-8 8" }));
  close.addEventListener("click", () => { choose(); bar.remove(); });
  bar.append(link, close);
  $(".hero").before(bar);
}
offer();

// Theme preview: override page color variables. Before any selection, follow system light/dark.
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
  button.append(top, body, span("sw-name", WORDS.themes[theme.id]));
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

// Ripple the new theme outward from the clicked swatch.
function change(apply, from) {
  if (!document.startViewTransition || calm.matches) return apply();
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
