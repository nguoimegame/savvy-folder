// Combine site/template.html with each string file in site/i18n/ into static pages in target/site.
// Run: node scripts/build-site.mjs. Fails on missing strings, bad tags, or invalid placeholders.
import { cpSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const SITE = join(dirname(fileURLToPath(import.meta.url)), "..", "site");
const OUT = join(SITE, "..", "target", "site");
const HOME = "https://savvyfolder.com/";

// Only update here when cutting a new release.
const RELEASE = { version: "0.2.0", mb: 8, sha: "4f0e1dff4924c3a796201e8334655982c82914be416ea84c0c27d7f508eff8e6" };
const MEASURED = new Date(Date.UTC(2026, 11, 29));

// id is the string filename and site subdirectory. The default language lives at the root.
const DEFAULT = "en";
const LANGS = [
  { id: "en", tag: "en", og: "en_US", name: "English" },
  { id: "vi", tag: "vi", og: "vi_VN", name: "Tiếng Việt" },
  { id: "zh", tag: "zh-Hans", og: "zh_CN", name: "简体中文" },
  { id: "hi", tag: "hi", og: "hi_IN", name: "हिन्दी" },
  { id: "es", tag: "es", og: "es_ES", name: "Español" },
  { id: "ar", tag: "ar", og: "ar_AR", name: "العربية", dir: "rtl" },
  { id: "fr", tag: "fr", og: "fr_FR", name: "Français" },
  { id: "pt", tag: "pt-BR", og: "pt_BR", name: "Português" },
  { id: "ru", tag: "ru", og: "ru_RU", name: "Русский" },
  { id: "id", tag: "id", og: "id_ID", name: "Bahasa Indonesia" },
  { id: "de", tag: "de", og: "de_DE", name: "Deutsch" },
  { id: "ja", tag: "ja", og: "ja_JP", name: "日本語" },
];

// Demo search box, same order as "files": extension, folder, size (bytes), days since modified.
const FILES = [
  ["md", 0, 115, 1], ["xlsx", 0, 47e4, 3], ["pdf", 0, 12e5, 4], ["xlsx", 0, 9e4, 5], ["pptx", 0, 85e5, 6], ["txt", 0, 3e3, 8],
  ["mp4", 0, 61e6, 9], ["zip", 1, 48e6, 10], ["psd", 1, 36e6, 12], ["jpg", 1, 9e6, 13], ["jpg", 1, 7e6, 14], ["jpg", 1, 6e6, 16],
  ["jpg", 1, 5e6, 17], ["dwg", 2, 22e6, 18], ["dwg", 2, 17e6, 20], ["png", 2, 12e6, 21], ["xlsx", 2, 2e6, 22], ["docx", 3, 3e6, 23],
  ["pptx", 3, 14e6, 25], ["mp4", 3, 4e7, 26], ["pdf", 3, 2e6, 27], ["xlsx", 3, 1e6, 29],
];
const HITS = [0, 16, 17, 18, 21];
const EXCLUDED = 18;

// Demo batch rename: camera file name, date modified.
const PHOTOS = [
  ["IMG_2041.jpg", "2026-12-12"], ["IMG_2042.jpg", "2026-12-12"], ["IMG_2057.jpg", "2026-12-13"],
  ["DSC_0113.jpg", "2026-12-13"], ["DSC_0127.jpg", "2026-12-14"], ["VID_0007.mp4", "2026-12-14"],
];

const attr = (s) => s.replaceAll("&", "&amp;").replaceAll('"', "&quot;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
const fill = (s, values) => s.replace(/\{(\w+)\}/g, (all, k) => values[k] ?? all);
// Same as fold in site/main.js.
const fold = (s) => [...s.normalize("NFC").toLowerCase()].map((c) => (c === "đ" ? "d" : c.normalize("NFD")[0])).join("");

const read = (id) => JSON.parse(readFileSync(join(SITE, "i18n", `${id}.json`), "utf8"));
const base = read("vi");

function check(id, words) {
  const bad = [];
  const shape = (v) => (typeof v !== "string" ? "" : (v.match(/<\/?\w+>|\{\w+\}/g) ?? []).sort().join(" "));
  for (const k of Object.keys(base)) {
    if (!(k in words)) bad.push(`thiếu "${k}"`);
    else if (shape(words[k]) !== shape(base[k])) bad.push(`"${k}" sai thẻ hoặc chỗ điền: ${shape(words[k])}`);
    else if (typeof words[k] === "string" && !words[k].trim()) bad.push(`"${k}" để trống`);
  }
  for (const k of Object.keys(words)) if (!(k in base)) bad.push(`thừa "${k}"`);
  if (bad.length === 0) {
    if (words.files.length !== FILES.length || words.dirs.length !== base.dirs.length) bad.push("sai số file hoặc thư mục mẫu");
    words.files.forEach((f, i) => { if (!f.endsWith(`.${FILES[i]?.[0]}`)) bad.push(`"${f}" sai đuôi`); });
    if (new Set(words.files).size !== words.files.length) bad.push("tên file mẫu bị trùng");
    if (Object.keys(words["themes.names"]).join() !== Object.keys(base["themes.names"]).join()) bad.push("sai danh sách theme");
    const q = fold(words["find.q"]);
    const has = (test) => words.files.flatMap((f, i) => (test(fold(f)) ? [i] : [])).join();
    if (has((f) => q.split(" ").every((w) => f.includes(w))) !== HITS.join()) bad.push(`"${words["find.q"]}" không ra đúng 5 file mẫu`);
    if (has((f) => f.includes(q)) !== HITS.join()) bad.push(`cụm "${words["find.q"]}" trong ngoặc kép không ra đúng 5 file mẫu`);
    if (has((f) => f.includes(fold(words["find.not"]))) !== String(EXCLUDED)) bad.push(`"${words["find.not"]}" không chỉ khớp file thứ ${EXCLUDED + 1}`);
  }
  if (bad.length) throw new Error(`site/i18n/${id}.json:\n  ${bad.join("\n  ")}`);
}

const template = readFileSync(join(SITE, "template.html"), "utf8");
const pages = LANGS.map((lang) => ({ ...lang, words: read(lang.id), path: lang.id === DEFAULT ? "" : `${lang.id}/` }));
for (const { id, words } of pages) check(id, words);
const extra = readdirSync(join(SITE, "i18n")).map((f) => basename(f, ".json")).filter((id) => !LANGS.some((l) => l.id === id));
if (extra.length) throw new Error(`Chưa khai báo trong LANGS: ${extra}`);

function render({ id, tag, og, dir = "ltr", name, words, path }) {
  const root = path ? "../" : "";
  const num = new Intl.NumberFormat(`${tag}-u-nu-latn`);
  const size = (b) => (b < 1e3 ? `\u2066${b} B\u2069` : b < 1e6 ? `${num.format(Math.round(b / 1e3))} ${words["unit.kb"]}` : `${num.format(Math.round(b / 1e5) / 10)} ${words["unit.mb"]}`);
  const files = words.files.map((f, i) => [f, words.dirs[FILES[i][1]], FILES[i][2], FILES[i][3]]);
  const values = {
    version: RELEASE.version, size: `${RELEASE.mb} ${words["unit.mb"]}`, date: new Intl.DateTimeFormat(`${tag}-u-nu-latn`, { dateStyle: "long", timeZone: "UTC" }).format(MEASURED),
  };
  // Strings needed by main.js at runtime.
  const live = {
    number: `${tag}-u-nu-latn`, kb: words["unit.kb"], mb: words["unit.mb"], count: words["find.count"], all: words["find.all"], none: words["find.none"],
    copied: words.copied, fail: words["copy.fail"], close: words.close, themes: words["themes.names"], files,
    photos: PHOTOS, empty: words["ren.empty"], bad: words["ren.bad"], same: words["ren.same"],
    offers: pages.filter((p) => p.id !== id).map((p) => ({ tag: p.tag, dir: p.dir ?? "ltr", href: root + p.path || "./", text: p.words["lang.offer"] })),
  };
  const special = {
    root, tag, og, dir, langname: name, home: HOME, url: HOME + path, setup: `SavvyFolder-${RELEASE.version}-setup.exe`, version: RELEASE.version, sha: RELEASE.sha,
    alternates: pages.map((p) => `<link rel="alternate" hreflang="${p.tag}" href="${HOME}${p.path}">`).concat(`<link rel="alternate" hreflang="x-default" href="${HOME}">`).join("\n"),
    langs: pages.map((p) => `<li><a href="${root + p.path || "./"}" lang="${p.tag}" hreflang="${p.tag}"${p.id === id ? ' aria-current="page"' : ""}>${p.name}</a></li>`).join("\n        "),
    hits: HITS.map((i) => `<li><span class="name">${attr(files[i][0])}</span><span class="dir">${attr(files[i][1])}</span><span class="size">${size(files[i][2])}</span></li>`).join("\n        "),
    renames: PHOTOS.map(([old], i) => `<li><span class="old">${old}</span><span class="new" dir="ltr">${attr(words["ren.word"])} ${String(i + 1).padStart(2, "0")}${old.slice(old.lastIndexOf("."))}</span></li>`).join("\n        "),
    // Each claim stays on one line when it fits.
    claims: words["h1.b"].split(/(?<=,) |(?<=[、])/).map((s) => `<span>${s}</span>`).join(words["h1.b"].includes("、") ? "" : " "),
    project: words.dirs[0],
    count: fill(words["find.count"], { n: HITS.length, m: FILES.length }),
    words: JSON.stringify(live).replaceAll("<", "\\u003c"),
  };
  const word = (key) => {
    if (typeof words[key] !== "string") throw new Error(`template.html gọi câu không có: ${key}`);
    return fill(words[key], values);
  };
  // {{text}}, {{text|href per <a>}}, {{@text}} in attributes, {{=value}}, {{n:number}},
  // {{x:number}} for "Nx faster".
  return template.replace(/\{\{([@=]|n:|x:)?([^|}]+)((?:\|[^|}]+)*)\}\}/g, (_, kind, key, links) => {
    if (kind === "=") {
      if (!(key in special)) throw new Error(`template.html gọi giá trị không có: ${key}`);
      return special[key];
    }
    if (kind === "n:") return num.format(+key);
    if (kind === "x:") return fill(words["bench.times"], { n: num.format(+key) });
    if (kind === "@") return attr(word(key));
    const urls = links.split("|").slice(1);
    const html = word(key).replaceAll("<a>", () => `<a href="${urls.shift() ?? ""}">`);
    if (html.includes('href=""') || urls.length) throw new Error(`template.html: số link không khớp ở ${key}`);
    return html;
  });
}

rmSync(OUT, { recursive: true, force: true });
cpSync(SITE, OUT, { recursive: true, filter: (from) => !["template.html", "i18n"].includes(basename(from)) });
for (const page of pages) {
  mkdirSync(join(OUT, page.path), { recursive: true });
  writeFileSync(join(OUT, page.path, "index.html"), render(page));
}
// English lived at /en/ until it became the default: keep old links working.
mkdirSync(join(OUT, DEFAULT), { recursive: true });
writeFileSync(join(OUT, DEFAULT, "index.html"), `<!doctype html>
<html lang="${DEFAULT}">
<meta charset="utf-8">
<title>SavvyFolder</title>
<link rel="canonical" href="${HOME}">
<script>location.replace("../" + location.hash)</script>
<meta http-equiv="refresh" content="0; url=../">
<a href="../">SavvyFolder</a>
</html>
`);
// The app reads this file to notify about new versions and to verify the installer it downloads.
writeFileSync(join(OUT, "latest.json"), JSON.stringify({ version: RELEASE.version, sha256: RELEASE.sha }));
console.log(`${pages.length} ngôn ngữ, ra ${OUT}`);
