// Cổng 2: ô đầu tiên của Bản đồ với thư mục 100.000 file, và RAM sau khi rời Bản đồ.
// Chạy sau `cargo build --release --workspace`.
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { launch, privateMemoryMb, sleep, targetDir } from "./app.mjs";

// File trong fixtures/100k dài 0 byte nên không có ô nào để vẽ: bài này cần file có dung lượng.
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

  // Bấm và đo ngay trong trang, để không tính thời gian đi lại của Playwright.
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
  // Kết quả quét được giữ 5 phút rồi trả RAM.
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
