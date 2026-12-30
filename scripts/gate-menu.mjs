// Context menu gate: time from right-click to menu painted, right after app launch and on later opens.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { launch, sleep, targetDir } from "./app.mjs";

const LIMIT_MS = 50;
const dir = join(targetDir, "fixtures", "menu");
mkdirSync(join(dir, "thu muc"), { recursive: true });
for (const name of ["a.txt", "b.jpg", "c.zip", "d.pdf"]) writeFileSync(join(dir, name), "x");

const app = await launch(["--open", dir]);
try {
  const { page } = app;
  await page.waitForSelector(".row:not(.placeholder)", { timeout: 30_000 });
  await page.evaluate(() => {
    window.addEventListener("contextmenu", (e) => {
      const from = e.timeStamp;
      window.shown = new Promise((resolve) => {
        const look = () =>
          document.querySelector(".popup")
            ? requestAnimationFrame(() => setTimeout(() => resolve(performance.now() - from)))
            : requestAnimationFrame(look);
        look();
      });
    }, true);
  });
  const press = async (name) => {
    await page.locator(".row", { hasText: name }).click({ button: "right" });
    return page.evaluate(() => window.shown);
  };
  const first = await press("a.txt");
  await page.getByRole("menuitem", { name: "Ứng dụng khác" }).click();
  const from = Date.now();
  await page.waitForFunction(() => document.querySelectorAll(".popup")[1]?.querySelector("button"), null, { timeout: 20_000 });
  const firstOthersMs = Date.now() - from;
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");
  const later = [];
  for (let i = 0; i < 3; i++) {
    for (const name of ["thu muc", "a.txt", "b.jpg", "c.zip", "d.pdf"]) {
      later.push(await press(name));
      await page.keyboard.press("Escape");
      await sleep(60);
    }
  }
  const round = (n) => Math.round(n * 10) / 10;
  const result = { firstMs: round(first), medianMs: round(later.sort((a, b) => a - b)[later.length >> 1]), worstMs: round(later.at(-1)), firstOthersMs };
  console.log(result);
  if (Math.max(first, ...later) > LIMIT_MS) {
    console.error(`KHÔNG ĐẠT: phải dưới ${LIMIT_MS} ms`);
    process.exitCode = 1;
  }
} finally {
  await app.close();
}
