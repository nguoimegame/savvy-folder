// Cổng 1: hiện dòng đầu, cuộn và RAM với thư mục 100.000 file.
// Chạy sau: cargo test -p sfe-core --release --test perf -- --ignored
import { join } from "node:path";
import { launch, privateMemoryMb, sleep, targetDir } from "./app.mjs";

const app = await launch(["--open", join(targetDir, "fixtures", "100k")]);
const result = {};
try {
  const { page, child } = app;
  await page.waitForSelector(".row:not(.placeholder)", { timeout: 30_000 });
  await page.waitForFunction(() => document.querySelector("footer").textContent.trim() === "100.000 mục", null, { timeout: 30_000 });

  const firsts = [];
  for (let i = 0; i < 5; i++) {
    await page.evaluate(() => performance.clearMarks());
    await page.press('input[aria-label="Đường dẫn"]', "Enter");
    await page.waitForFunction(() => performance.getEntriesByName("sfe:first-row").length > 0, null, { timeout: 30_000 });
    firsts.push(await page.evaluate(() => performance.getEntriesByName("sfe:first-row")[0].startTime - performance.getEntriesByName("sfe:open")[0].startTime));
    await sleep(800);
  }
  result.firstRowMs = Math.round(firsts.sort((a, b) => a - b)[2]);

  const frames = await page.evaluate(async () => {
    const scroller = document.querySelector(".scroller");
    const deltas = [];
    let blank = 0;
    let last = performance.now();
    const end = last + 5000;
    await new Promise((done) => {
      const step = (now) => {
        deltas.push(now - last);
        last = now;
        blank += document.querySelector(".row.placeholder") ? 1 : 0;
        scroller.scrollTop += 37 * 8;
        if (now < end) requestAnimationFrame(step);
        else done();
      };
      requestAnimationFrame(step);
    });
    deltas.sort((a, b) => a - b);
    return { frames: deltas.length, median: deltas[deltas.length >> 1], p95: deltas[Math.floor(deltas.length * 0.95)], blank };
  });
  result.frameP95Ms = Math.round(frames.p95 * 10) / 10;
  result.frameMedianMs = Math.round(frames.median * 10) / 10;
  result.framesIn5s = frames.frames;
  result.framesWithPlaceholder = frames.blank;

  await sleep(10_000);
  const memory = privateMemoryMb(child.pid);
  result.idleMb = memory.mb;
  result.processes = memory.processes;
} finally {
  await app.close();
}

const pass = { firstRow: result.firstRowMs < 100, scroll: result.frameP95Ms <= 20, memory: result.idleMb < 300 };
console.log(JSON.stringify({ ...result, pass }, null, 2));
process.exit(Object.values(pass).every(Boolean) ? 0 : 1);
