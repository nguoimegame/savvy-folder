// Collect licenses for all libraries shipped in the app into one file for the installer package.
// Usage: node scripts/licenses.mjs <output-file>
// Build-only and test-only dependencies are excluded since they are not shipped.
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const out = process.argv[2];
if (!out) {
  console.error("Dùng: node scripts/licenses.mjs <file ra>");
  process.exit(2);
}
const cargo = (...args) => execFileSync("cargo", args, { cwd: root, encoding: "utf8", maxBuffer: 1 << 28 });

/** Contents of license files and copyright notices in a library's directory. */
const textsIn = (dir) =>
  readdirSync(dir)
    .filter((name) => /^(licen[cs]e|copying|copyright|notice|unlicense)/i.test(name) && statSync(join(dir, name)).isFile())
    .sort()
    .map((name) => readFileSync(join(dir, name), "utf8").replaceAll("\r\n", "\n").trim());

function crates() {
  const { packages } = JSON.parse(cargo("metadata", "--format-version", "1", "--locked"));
  const tree = cargo("tree", "--workspace", "--locked", "-e", "normal", "--target", "x86_64-pc-windows-msvc", "--prefix", "none", "--format", "{p}");
  const used = new Set(tree.split("\n").map((line) => line.split(" ").slice(0, 2).join(" ")));
  return packages
    .filter((p) => p.source && used.has(`${p.name} v${p.version}`))
    .map((p) => ({ name: p.name, version: p.version, license: p.license, by: p.authors.join(", "), url: p.repository, texts: textsIn(dirname(p.manifest_path)) }));
}

function modules() {
  const { packages } = JSON.parse(readFileSync(join(root, "ui", "package-lock.json"), "utf8"));
  return Object.entries(packages)
    .filter(([path, p]) => path && !p.dev && !p.optional)
    .map(([path, p]) => {
      const dir = join(root, "ui", path);
      if (!existsSync(dir)) throw new Error(`Chưa có ${path}: chạy npm --prefix ui ci trước`);
      const info = JSON.parse(readFileSync(join(dir, "package.json"), "utf8"));
      return { name: info.name, version: info.version, license: p.license, by: info.author?.name ?? info.author, url: info.repository?.url ?? info.repository, texts: textsIn(dir) };
    });
}

/** The Rust standard library is also linked into the exe. */
function rust() {
  const doc = join(execFileSync("rustc", ["--print", "sysroot"], { encoding: "utf8" }).trim(), "share", "doc", "rust");
  if (!existsSync(doc)) throw new Error(`Không thấy giấy phép của Rust ở ${doc}`);
  // `COPYRIGHT.html` also covers the compiler, which is not shipped. Strip HTML tags from the
  // library notice.
  const plain = readFileSync(join(doc, "COPYRIGHT-library.html"), "utf8")
    .replace(/<(style|script|head)[\s\S]*?<\/\1>/g, "")
    .replace(/<[^>]+>/g, "")
    .replaceAll("&lt;", "<").replaceAll("&gt;", ">").replaceAll("&quot;", '"').replaceAll("&#34;", '"').replaceAll("&#39;", "'").replaceAll("&#x27;", "'").replaceAll("&amp;", "&")
    .replaceAll("\r\n", "\n")
    .replace(/[ \t]+$/gm, "")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
  const texts = [plain, ...["MIT", "Apache-2.0"].map((id) => readFileSync(join(doc, "licenses", `${id}.txt`), "utf8").replaceAll("\r\n", "\n").trim())];
  const version = execFileSync("rustc", ["--version"], { encoding: "utf8" }).split(" ")[1];
  return { name: "Rust standard library", version, license: "MIT OR Apache-2.0", by: "The Rust Project Developers", url: "https://github.com/rust-lang/rust", texts };
}

/** Libraries without a bundled license file: standard text of their declared license. */
function standard({ name, license, by }) {
  const file = join(root, "scripts", "licenses", `${license}.txt`);
  if (!existsSync(file)) return [];
  return [readFileSync(file, "utf8").replaceAll("\r\n", "\n").replace(/\[year\],? \[fullname\]/, by || `${name} contributors`).trim()];
}

const all = [rust(), ...crates(), ...modules()]
  .map((p) => ({ ...p, by: (p.by ?? "").replace(/\s*<[^>]*>/g, "") }))
  .map((p) => (p.texts.length ? p : { ...p, texts: standard(p) }))
  .sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
const missing = all.filter((p) => !p.license || !p.texts.length);
if (missing.length) {
  console.error(`Thiếu giấy phép: ${missing.map((p) => `${p.name} (${p.license ?? "không khai báo"})`).join(", ")}`);
  process.exit(1);
}

// Many libraries share the same license text: include each text only once.
const texts = new Map();
for (const p of all) for (const text of p.texts) texts.set(text, [...(texts.get(text) ?? []), `${p.name} ${p.version}`]);
const line = "=".repeat(80);
writeFileSync(
  out,
  [
    "SavvyFolder dùng các thư viện dưới đây. Mỗi thư viện giữ giấy phép riêng của nó.",
    "Third-party software included in SavvyFolder.",
    "",
    ...all.map((p) => [`- ${p.name} ${p.version}: ${p.license}`, p.by, String(p.url ?? "").replace(/^git\+/, "")].filter(Boolean).join(" | ")),
    ...[...texts].flatMap(([text, users]) => ["", line, `Dùng cho / Applies to: ${users.join(", ")}`, line, "", text]),
    "",
  ].join("\n"),
);
console.log(`${all.length} thư viện, ${texts.size} bản văn: ${out}`);
