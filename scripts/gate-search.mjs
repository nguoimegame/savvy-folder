// Cổng của tìm kiếm: dòng kết quả đầu, tốc độ khi gõ, và RAM sau khi rời tìm kiếm.
// Chạy sau: cargo test -p sfe-core --release --test perf -- --ignored
// `--no-idle` bỏ phần chờ 5 phút (dữ liệu đọc xong được giữ 5 phút rồi mới trả RAM).
import { join } from "node:path";
import { launch, privateMemoryMb, sleep, targetDir } from "./app.mjs";

const idle = !process.argv.includes("--no-idle");
const app = await launch(["--open", join(targetDir, "fixtures", "100k")]);
const result = {};
const BOX = "[role=searchbox][aria-label^='Tìm trong']";
const median = (list) => Math.round(list.sort((a, b) => a - b)[list.length >> 1]);

/** Gõ `query` vào ô tìm, trả về số ms tới khi bảng hiện kết quả của câu đó. Số kết quả phải khác câu trước. */
const type = (page, query) =>
  page.evaluate(
    ({ query, selector }) =>
      new Promise((resolve, reject) => {
        const box = document.querySelector(selector);
        const status = () => document.querySelector(".search-status")?.textContent;
        const before = status();
        const from = performance.now();
        const timer = setTimeout(() => reject(new Error(`Không thấy kết quả cho ${query}`)), 20_000);
        const look = () => {
          if (status() === before || !document.querySelector(".row:not(.placeholder)")) return requestAnimationFrame(look);
          clearTimeout(timer);
          resolve(performance.now() - from);
        };
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(box, query);
        box.dispatchEvent(new Event("input", { bubbles: true }));
        requestAnimationFrame(look);
      }),
    { query, selector: BOX },
  );

try {
  const { page, child } = app;
  await page.waitForSelector(".row:not(.placeholder)", { timeout: 30_000 });
  await sleep(500); // ngay sau khi mở, WebView2 đôi khi chưa nhận phím từ công cụ gỡ lỗi
  // Mở tìm kiếm và gõ ngay, khi app còn chưa đọc xong.
  await page.keyboard.press("Control+k");
  await page.waitForSelector(BOX);
  result.openAndTypeMs = Math.round(await type(page, "bao cao"));
  const read = () => page.waitForFunction(() => document.querySelector(".search-status").textContent.includes(" trong "), null, { timeout: 30_000 });
  await read();
  const firsts = [];
  for (let i = 0; i < 5; i++) {
    await page.evaluate(() => performance.clearMarks());
    await page.keyboard.press("F5"); // đọc lại từ đầu với câu đang gõ
    await page.waitForFunction(() => performance.getEntriesByName("sfe:first-row").length > 0, null, { timeout: 30_000 });
    firsts.push(await page.evaluate(() => performance.getEntriesByName("sfe:first-row")[0].startTime - performance.getEntriesByName("sfe:open")[0].startTime));
    await read();
    await sleep(500);
  }
  result.firstResultMs = median(firsts);

  // Tên trong thư mục mẫu là "Tài liệu báo cáo {số}.docx", nên thêm mỗi chữ số thì số kết quả lại khác.
  const keys = [];
  for (const digits of ["12345", "98765", "40404"]) {
    for (let n = 1; n <= digits.length; n++) keys.push(await type(page, `bao cao ${digits.slice(0, n)}`));
  }
  result.keyToResultsMs = median(keys);
  result.searchingMb = privateMemoryMb(child.pid).mb;

  await page.keyboard.press("Escape");
  if (idle) {
    await sleep(310_000);
    result.idleMb = privateMemoryMb(child.pid).mb;
  }
} finally {
  await app.close();
}

const pass = { firstResult: result.firstResultMs < 300, ...(idle && { memory: result.idleMb < 300 }) };
console.log(JSON.stringify({ ...result, pass }, null, 2));
process.exit(Object.values(pass).every(Boolean) ? 0 : 1);
