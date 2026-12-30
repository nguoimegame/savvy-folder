// Capture app screenshots for the landing page and README, in English, using the site's sample
// files. Run after release build: node scripts/shots.mjs. Runs with isolated temporary settings
// so it does not touch the user's app.
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, truncateSync, utimesSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launch, sleep, targetDir } from "./app.mjs";
import "./build-site.mjs";

const { chromium } = createRequire(new URL("../ui/package.json", import.meta.url))("playwright-core");
const IMAGES = "site/images";
const VIEW = { width: 1280, height: 800, deviceScaleFactor: 1.5625, mobile: false }; // outputs 2000 × 1250

const built = readFileSync("target/site/en/index.html", "utf8");
const { files } = JSON.parse(/<script type="application\/json" id="words">(.*?)<\/script>/s.exec(built)[1]);
const project = files[0][1];
// Placed in a shared folder so screenshots do not expose the username.
const dir = join(process.env.PUBLIC, "Documents", project);
if (existsSync(dir)) throw new Error(`${dir} đã có sẵn, không ghi đè`);

const plan = "# Café plan for Q1\n\n- Agree on the scope\n- Build a first version\n- Invite people to try it\n\nDue: by end of March.\n";
const shots = {};
const temp = mkdtempSync(join(tmpdir(), "sfe-shots-"));
process.env.SFE_DEBUG_PORT ??= "9444";
let app;
try {
  for (const [name, folder, size, days] of files) {
    const parent = folder === project ? dir : join(dir, folder);
    mkdirSync(parent, { recursive: true });
    const path = join(parent, name);
    writeFileSync(path, name.endsWith(".md") ? plan : "");
    if (!name.endsWith(".md")) truncateSync(path, size);
    const at = new Date(Date.now() - days * 864e5 - (size % 9) * 47e5);
    utimesSync(path, at, at);
  }

  for (const folder of new Set(files.map((f) => f[1]))) if (folder !== project) utimesSync(join(dir, folder), new Date(Date.now() - 2 * 864e5), new Date(Date.now() - 2 * 864e5));

  app = await launch(["--open", dir], { SFE_DATA_DIR: join(temp, "data"), WEBVIEW2_USER_DATA_FOLDER: join(temp, "webview") }, "en");
  const { page } = app;
  const cdp = await page.context().newCDPSession(page);
  await cdp.send("Emulation.setDeviceMetricsOverride", VIEW);
  const shoot = async (name, scheme) => {
    await page.emulateMedia({ colorScheme: scheme });
    await page.mouse.move(640, 798);
    await sleep(1500);
    shots[name] = (await cdp.send("Page.captureScreenshot", { format: "png" })).data;
  };
  await page.locator(".row", { hasText: files[0][0] }).click({ timeout: 15_000 });
  // Hide the capture machine's drive capacity and dismiss the default-explorer prompt.
  const later = page.getByRole("button", { name: "Later", exact: true });
  if (await later.isVisible()) await later.click();
  const drive = page.getByText(/ free$/).first();
  if (await drive.isVisible()) await page.getByText("Drives", { exact: true }).click();
  await drive.waitFor({ state: "hidden", timeout: 5000 });
  await shoot("list", "light");
  await shoot("dark", "dark");
  await page.getByRole("button", { name: "Space map", exact: true }).click({ timeout: 8000 });
  await page.getByText(`${files.length} files`).waitFor({ timeout: 10_000 });
  await shoot("map", "light");
} finally {
  await app?.close();
  rmSync(dir, { recursive: true, force: true });
}

// Edge ships with Windows 11: use it to resize, compress to WebP, and capture the share image.
const edge = await chromium.launch({ channel: "msedge" });
try {
  const page = await edge.newPage({ viewport: { width: 1200, height: 630 }, colorScheme: "light", reducedMotion: "reduce", locale: "en" });
  const encode = (png, width, type, quality) => page.evaluate(async ([data, w, t, q]) => {
    const image = new Image();
    image.src = `data:image/png;base64,${data}`;
    await image.decode();
    const canvas = Object.assign(document.createElement("canvas"), { width: w, height: Math.round((image.height * w) / image.width) });
    const c = canvas.getContext("2d");
    c.imageSmoothingQuality = "high";
    c.drawImage(image, 0, 0, canvas.width, canvas.height);
    return canvas.toDataURL(t, q).split(",")[1];
  }, [png, width, type, quality]);
  const save = (path, data) => writeFileSync(path, Buffer.from(data, "base64"));
  for (const [name, png] of Object.entries(shots)) {
    for (const width of [1000, 2000]) save(join(IMAGES, `${name}-${width}.webp`), await encode(png, width, "image/webp", 0.82));
  }
  save("docs/images/app.png", await encode(shots.list, 1400, "image/png"));

  // The share image is the hero section of the English page with buttons removed.
  await import("./build-site.mjs?og");
  await page.route("http://site/**", (route) => {
    const path = new URL(route.request().url()).pathname;
    return route.fulfill({ path: join(targetDir, "site", path.endsWith("/") ? `${path}index.html` : path) });
  });
  await page.goto("http://site/en/", { waitUntil: "networkidle" });
  await page.addStyleTag({ content: `
    .top nav, .langs, .gh, .get, .offer { display: none !important; }
    .wrap { width: 1128px; }
    .hero { padding-bottom: 300px; }
    .intro { grid-template-columns: 640px 1fr; align-items: center; padding-block: 24px 34px; }
    .intro h1 { grid-column: 1; font-size: 60px; }
    .intro .pitch { font-size: 18px; }
    .compare { margin-top: -300px; }` });
  await page.screenshot({ path: join(IMAGES, "og.png") });
} finally {
  await edge.close();
}

// WebView2 exits slower than the app, so clean up last; if still locked, let Windows clean temp.
for (let i = 0; i < 20 && existsSync(temp); i++) {
  try { rmSync(temp, { recursive: true, force: true }); } catch { await sleep(250); }
}
