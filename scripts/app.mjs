// Mở bản release với cổng gỡ lỗi của WebView2 và nối Playwright vào.
import { execFileSync, spawn } from "node:child_process";
import { createRequire } from "node:module";
import { join, resolve } from "node:path";

const require = createRequire(new URL("../ui/package.json", import.meta.url));
const { chromium } = require("playwright-core");

export const targetDir = resolve(process.env.CARGO_TARGET_DIR ?? "target");
export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** Các script tìm nút theo chữ tiếng Việt, còn app thì theo ngôn ngữ Windows: đặt `lang` cho chắc. */
async function speak(page, lang) {
  await page.waitForSelector(".bar", { timeout: 30_000 });
  const changed = await page.evaluate((code) => {
    const before = localStorage.getItem("sfe.lang");
    localStorage.setItem("sfe.lang", JSON.stringify(code));
    return before !== JSON.stringify(code);
  }, lang);
  if (changed) await page.reload();
}

export async function launch(args, env = {}, lang = "vi") {
  // Đổi cổng khi có một bản app khác đang được thử cùng lúc.
  const port = Number(process.env.SFE_DEBUG_PORT ?? 9333);
  const child = spawn(join(targetDir, "release", "savvyfolder.exe"), args, {
    env: { ...process.env, ...env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}` },
    stdio: "ignore",
  });
  for (let i = 0; i < 100; i++) {
    await sleep(200);
    try {
      const browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`);
      const page = browser.contexts()[0]?.pages()[0];
      if (page) await speak(page, lang);
      if (page) return { child, browser, page, close: async () => { await browser.close().catch(() => {}); child.kill(); } };
    } catch {
      // app chưa sẵn sàng
    }
  }
  child.kill();
  throw new Error("Không nối được vào app");
}

/** Private working set (MB) của app cùng mọi tiến trình con. */
export function privateMemoryMb(pid) {
  const script = `
    $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId
    $ids = @(${pid}); $todo = @(${pid})
    while ($todo) { $todo = @($all | Where-Object { $todo -contains $_.ParentProcessId -and $ids -notcontains $_.ProcessId } | ForEach-Object ProcessId); $ids += $todo }
    $m = Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess } | Measure-Object WorkingSetPrivate -Sum
    "$([math]::Round($m.Sum / 1MB)) $($m.Count)"`;
  const [mb, processes] = execFileSync("powershell", ["-NoProfile", "-Command", script]).toString().trim().split(" ").map(Number);
  return { mb, processes };
}
