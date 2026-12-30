// Compare the app against File Explorer on the same folder, window size, and view (see
// bench-window.ps1). Run after `cargo build --release --workspace`.
// Usage: node scripts/bench-explorer.mjs [runs]
// Opens and closes several windows; File Explorer runs with `/separate` to leave open windows
// alone.
import { execFileSync, spawn } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { launch, privateMemoryMb, sleep, targetDir } from "./app.mjs";

const RUNS = Number(process.argv[2] ?? 7);
const SIZE = { x: 60, y: 60, w: 2100, h: 1400 };
// Do not place inside `target`: Cargo disables indexing there, so File Explorer's search box
// would find nothing.
const samples = join(tmpdir(), "sfe-so-sanh");
const root = join(samples, "goc");
const packed = join(samples, "trong-zip");
const zip = join(samples, "hai-muoi-nghin.zip");
const [small, big] = ["nam-nghin", "tram-nghin"].map((n) => join(root, n));
const HIT = "40404";
/** File Explorer caches opened ZIP contents, so each run uses a fresh copy to measure cold open. */
const copyOf = (i) => join(root, `lan-${i}.zip`);

if (!existsSync(`${root}.done`)) {
  for (const [dir, count] of [[small, 5_000], [big, 100_000], [packed, 20_000]]) {
    mkdirSync(dir, { recursive: true });
    for (let i = 0; i < count; i++) writeFileSync(join(dir, `Tai lieu ${i}.txt`), "x".repeat((i % 500) + 1));
  }
  // Do not use tar: entry names become `./...` and File Explorer treats the ZIP as empty.
  execFileSync("powershell", ["-NoProfile", "-Command", `Add-Type -AssemblyName System.IO.Compression.FileSystem; if (Test-Path '${zip}') { [IO.File]::Delete('${zip}') }; [IO.Compression.ZipFile]::CreateFromDirectory('${packed}', '${zip}')`]);
  writeFileSync(`${root}.done`, "");
}

for (let i = 0; i <= RUNS; i++) {
  rmSync(copyOf(i), { force: true });
  copyFileSync(zip, copyOf(i));
}

const helper = spawn("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", join(dirname(fileURLToPath(import.meta.url)), "bench-window.ps1")], { stdio: ["pipe", "pipe", "inherit"] });
const replies = createInterface({ input: helper.stdout })[Symbol.asyncIterator]();
const ask = async (command) => {
  helper.stdin.write(`${JSON.stringify(command)}\n`);
  const { value, done } = await replies.next();
  if (done) throw new Error("Phần nhìn cửa sổ đã dừng");
  const reply = JSON.parse(value);
  if (reply.error) throw new Error(`${command.do}: ${reply.error}`);
  return reply;
};
/** ms from `from` until the list renders fully; checks the same top-left area in both apps. */
const finish = async (from, where, { ink = 2000, quiet = 1500, w = 1000 } = {}) => {
  const seen = await ask({ do: "finish", w, h: 800, quiet, most: 20_000, ink, ...where });
  if (seen.at < 0) throw new Error(`Danh sách không hiện: ${JSON.stringify(seen)}`);
  gaps.push(seen.gapMs);
  return Math.round(seen.at - from);
};
const gaps = [];
const median = (list) => [...list].sort((a, b) => a - b)[list.length >> 1];
const times = {};
const note = (task, who, ms) => ((times[task] ??= { app: [], explorer: [] })[who].push(ms), console.error(task, who, ms));

// --- File Explorer
const openExplorer = (dir) => ask({ do: "open", exe: "explorer.exe", args: `/separate,"${dir}"`, class: "CabinetWClass" });
const explorerTask = async (task, hwnd, command, options) => {
  await ask({ do: "watch", hwnd });
  const { from } = await ask({ ...command, hwnd });
  note(task, "explorer", await finish(from, { hwnd, changed: true }, options));
};
const goQuietly = async (hwnd, to) => (await ask({ do: "go", hwnd, to }), await sleep(1200));

// --- App
const exe = join(targetDir, "release", "savvyfolder.exe");
/** The app's list region, in physical pixels from the window corner. */
const listOf = (page) =>
  page.evaluate(() => {
    const r = document.querySelector(".scroller").getBoundingClientRect();
    return [r.left, r.top, r.width, r.height].map((n) => Math.round(n * devicePixelRatio));
  });
const appTask = async (task, app, act, options) => {
  await ask({ do: "watch", hwnd: app.hwnd });
  const from = Date.now();
  await act();
  note(task, "app", await finish(from, { region, changed: true }, options));
};
const pick = (page, name) => page.locator(".row", { hasText: name }).first().click();

const memory = {};
let before;
let app;
/** The app's list region; both the search box and list stay here throughout. */
let region;
try {
  // File Explorer remembers its window size from the last close: match the app, then restore it.
  const first = await openExplorer(small);
  await finish(first.from, { hwnd: first.hwnd });
  before = await ask({ do: "rect", hwnd: first.hwnd });
  await ask({ do: "size", hwnd: first.hwnd, ...SIZE });
  await sleep(500);
  await ask({ do: "close", hwnd: first.hwnd });

  app = await launch(["--open", root]);
  let { page } = app;
  await page.waitForSelector(".row:not(.placeholder)");
  region = await listOf(page);

  // New window test: close the app first, because a second instance reuses the first WebView2
  // process and would be artificially faster.
  await app.close();
  await sleep(1500);
  for (let i = 0; i < RUNS + 1; i++) {
    const mine = await ask({ do: "open", exe, args: `--open "${small}"` });
    try {
      note("Mở cửa sổ mới, 5.000 file", "app", await finish(mine.from, { region }));
    } finally {
      process.kill(mine.pid);
    }
    await sleep(1200);
    const theirs = await openExplorer(small);
    note("Mở cửa sổ mới, 5.000 file", "explorer", await finish(theirs.from, { hwnd: theirs.hwnd }));
    await ask({ do: "close", hwnd: theirs.hwnd });
    await sleep(1200);
  }

  app = await launch(["--open", root]);
  page = app.page;
  await page.waitForSelector(".row:not(.placeholder)");
  // App window: find by process.
  app.hwnd = Number(
    execFileSync("powershell", ["-NoProfile", "-Command", `(Get-Process -Id ${app.child.pid}).MainWindowHandle.ToInt64()`]).toString().trim(),
  );
  const explorer = await openExplorer(root);
  await finish(explorer.from, { hwnd: explorer.hwnd }, { ink: 300 });

  const home = async () => {
    await page.keyboard.press("Alt+ArrowLeft");
    await page.locator(".row", { hasText: "tram-nghin" }).first().waitFor();
    await sleep(500);
  };
  for (let i = 0; i < RUNS + 1; i++) {
    // First run only warms the disk cache and is discarded at the end.
    for (const [task, target, name] of [
      ["Mở thư mục 5.000 file", small, "nam-nghin"],
      ["Mở thư mục 100.000 file", big, "tram-nghin"],
      ["Mở ZIP 20.000 mục, lần đầu", copyOf(i), `lan-${i}.zip`],
      ["Mở ZIP 20.000 mục, mở lại", copyOf(i), `lan-${i}.zip`],
    ]) {
      await pick(page, name);
      await sleep(400);
      await appTask(task, app, () => page.keyboard.press("Enter"));
      if (target === big) {
        await appTask("Đảo thứ tự tên, 100.000 file", app, () => page.locator("[role=columnheader] button", { hasText: "Tên" }).first().click());
        await page.locator("[role=columnheader] button", { hasText: "Tên" }).first().click();
        await sleep(600);
        const box = page.locator("[role=searchbox][aria-label^='Tìm trong']");
        // Measure from when the search box opens: the app starts reading the folder immediately, before
        // typing.
        const search = async () => (await page.keyboard.press("Control+k"), await box.fill(HIT));
        await appTask("Tìm 1 file trong 100.000 file", app, search, { ink: 100, w: 480 });
        await page.keyboard.press("Escape");
        await sleep(600);
      }
      await home();
      await explorerTask(task, explorer.hwnd, { do: "go", to: target });
      if (target === big) {
        await explorerTask("Đảo thứ tự tên, 100.000 file", explorer.hwnd, { do: "sort", by: "prop:-System.ItemNameDisplay;" });
        await ask({ do: "sort", hwnd: explorer.hwnd, by: "prop:System.ItemNameDisplay;" });
        await sleep(1500);
        const found = await ask({ do: "find", hwnd: explorer.hwnd, text: HIT, name: `Tai lieu ${HIT}.txt` });
        if (found.at < 0) throw new Error("File Explorer không tìm thấy file");
        note("Tìm 1 file trong 100.000 file", "explorer", Math.round(found.at - found.from));
      }
      await goQuietly(explorer.hwnd, root);
    }
  }

  // RAM: both open on the 100,000-file folder, left idle for 15 seconds.
  await pick(page, "tram-nghin");
  await page.keyboard.press("Enter");
  await ask({ do: "go", hwnd: explorer.hwnd, to: big });
  await sleep(15_000);
  memory.app = privateMemoryMb(app.child.pid);
  memory.explorer = privateMemoryMb(explorer.pid);
  await app.close();
  await ask({ do: "close", hwnd: explorer.hwnd });
  await sleep(1500);
} finally {
  await app?.close();
  if (before) {
    const last = await openExplorer(root);
    await sleep(1500);
    await ask({ do: "size", hwnd: last.hwnd, ...before });
    await sleep(500);
  }
  await ask({ do: "end" });
  helper.stdin.end();
}

const result = {};
for (const [task, { app, explorer }] of Object.entries(times)) {
  const of = (list) => ({ medianMs: median(list.slice(1)), minMs: Math.min(...list.slice(1)), maxMs: Math.max(...list.slice(1)) });
  result[task] = { app: of(app), explorer: of(explorer) };
}
console.log(JSON.stringify({ runs: RUNS, shotEveryMs: Math.round(median(gaps)), result, memory }, null, 2));
