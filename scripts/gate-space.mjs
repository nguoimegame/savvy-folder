// Gate 2: first Space map tile on a 100,000-file folder, and RAM after leaving Space map.
// Run after `cargo build --release --workspace`.
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { launch, privateMemoryMb, sleep, targetDir } from "./app.mjs";

// Files in fixtures/100k are 0 bytes so no tiles render: this benchmark needs non-empty files.
const dir = join(targetDir, "fixtures", "100k-sized");
if (!existsSync(`${dir}.done`)) {
  mkdirSync(dir, { recursive: true });
  for (let i = 0; i < 100_000; i++) writeFileSync(join(dir, `Tài liệu ${i}.${["docx", "jpg", "mp4", "txt"][i % 4]}`), Buffer.alloc(i % 1000 ? (i % 500) + 1 : 65_536));
  writeFileSync(`${dir}.done`, "");
}

const app = await launch(["--open", dir]);
const result = {};
try {
  const { page, child } = app;
  await page.waitForSelector(".row:not(.placeholder)", { timeout: 30_000 });
  await page.waitForFunction(() => document.querySelector("footer").textContent.trim() === "100.000 mục", null, { timeout: 30_000 });
  await sleep(1000);

  // Click and measure inside the page to exclude Playwright round-trip overhead.
  await page.evaluate(() => {
    performance.clearMarks("sfe:first-tile");
    performance.mark("sfe:map");
    document.querySelector('.modes button[aria-label="Bản đồ"]').click();
  });
  await page.waitForFunction(() => performance.getEntriesByName("sfe:first-tile").length > 0, null, { timeout: 30_000 });
  result.firstTileMs = await page.evaluate(() =>
    Math.round(performance.getEntriesByName("sfe:first-tile")[0].startTime - performance.getEntriesByName("sfe:map")[0].startTime),
  );
  await page.waitForFunction(() => /^(?!Đang quét).*100\.000 file/.test(document.querySelector(".space-bar p").textContent), null, { timeout: 60_000 });
  result.scannedMs = await page.evaluate(() => Math.round(performance.now() - performance.getEntriesByName("sfe:map")[0].startTime));
  result.mapMb = privateMemoryMb(child.pid).mb;

  await page.click('.modes button[aria-label="Danh sách"]');
  await page.waitForSelector(".row:not(.placeholder)", { timeout: 30_000 });
  // Scan results are cached for 5 minutes before releasing RAM.
  await sleep(310_000);
  const memory = privateMemoryMb(child.pid);
  result.idleMb = memory.mb;
  result.processes = memory.processes;
} finally {
  await app.close();
}

const pass = { firstTile: result.firstTileMs < 500, memory: result.idleMb < 300 };
console.log(JSON.stringify({ ...result, pass }, null, 2));
process.exit(Object.values(pass).every(Boolean) ? 0 : 1);
