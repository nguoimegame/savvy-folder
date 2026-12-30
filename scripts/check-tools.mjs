// Opens the cleanup and performance dialogs in the real app, using only sample files and a sample
// process. Never cleans, uninstalls, or changes startup apps.
import { execFileSync, spawn } from "node:child_process";
import { copyFileSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launch, sleep, targetDir } from "./app.mjs";

// On the Windows drive, where the free space dialog has something to list.
const dir = join(tmpdir(), "sfe-thu", "tools");
const shots = join(targetDir, "tools-shots");
rmSync(dir, { recursive: true, force: true });
mkdirSync(dir, { recursive: true });
mkdirSync(shots, { recursive: true });
const powershell = (script) => execFileSync("powershell", ["-NoProfile", "-Command", script]).toString().trim();

// One sharp picture, a blurred copy, and a darkened copy.
powershell(`
  Add-Type -AssemblyName System.Drawing
  $w = 1600; $h = 1200
  $sharp = New-Object Drawing.Bitmap $w, $h
  $g = [Drawing.Graphics]::FromImage($sharp); $g.Clear('White'); $r = New-Object Random 7
  1..700 | % { $b = New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb($r.Next(256), $r.Next(256), $r.Next(256))); $g.FillRectangle($b, $r.Next($w), $r.Next($h), $r.Next(20, 160), $r.Next(20, 160)) }
  $sharp.Save('${join(dir, "net.jpg")}', 'Jpeg')
  $small = New-Object Drawing.Bitmap $sharp, 60, 45
  $soft = New-Object Drawing.Bitmap $w, $h; $s = [Drawing.Graphics]::FromImage($soft); $s.InterpolationMode = 'HighQualityBicubic'; $s.DrawImage($small, 0, 0, $w, $h)
  $soft.Save('${join(dir, "mo.jpg")}', 'Jpeg')
  $g.FillRectangle((New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(225, 0, 0, 0))), 0, 0, $w, $h)
  $sharp.Save('${join(dir, "toi.jpg")}', 'Jpeg')`);
writeFileSync(join(dir, "phim.mp4"), Buffer.alloc(3_000_000));
writeFileSync(join(dir, "bang.xlsx"), Buffer.alloc(1_000_000));

// A program of our own to put to sleep: waits for input and never comes to the front.
const exe = join(targetDir, "sfe-thu-ngu.exe");
copyFileSync(join(process.env.SystemRoot, "System32", "cmd.exe"), exe);
const idle = spawn(exe, ["/k"], { stdio: ["pipe", "ignore", "ignore"], windowsHide: true });
/** Whether Windows runs the sample program in efficiency mode. */
const efficient = () =>
  powershell(`
    Add-Type -Namespace W -Name K -MemberDefinition '[DllImport("kernel32.dll")] public static extern bool GetProcessInformation(IntPtr h, int c, uint[] s, uint n);'
    $s = [uint32[]](1, 0, 0); [void][W.K]::GetProcessInformation((Get-Process -Id ${idle.pid}).Handle, 4, $s, 12); $s[2] -band 1`) === "1";

const checks = {};
const app = await launch(["--open", dir]);
try {
  const { page } = app;
  await page.waitForSelector(".row:not(.placeholder)", { timeout: 30_000 });
  const command = async (text) => {
    await page.keyboard.press("Control+Shift+P");
    await page.getByRole("combobox").fill(text);
    await page.keyboard.press("Enter");
    return page.getByRole("dialog");
  };
  const done = async (dialog, name) => {
    await page.screenshot({ path: join(shots, `${name}.png`) });
    await page.keyboard.press("Escape");
    await dialog.waitFor({ state: "detached" });
  };

  let dialog = await command("Tìm ảnh mờ");
  await dialog.getByRole("checkbox").first().waitFor({ timeout: 60_000 });
  await sleep(1500);
  checks.photos = await dialog.locator("fieldset").allInnerTexts();
  await done(dialog, "anh");

  dialog = await command("Gỡ ứng dụng");
  let from = Date.now();
  await dialog.getByRole("row").first().waitFor({ timeout: 60_000 });
  checks.apps = { count: await dialog.getByRole("row").count(), ms: Date.now() - from };
  await done(dialog, "go-ung-dung");

  dialog = await command("Giải phóng dung lượng");
  from = Date.now();
  await dialog.getByRole("row").first().waitFor({ timeout: 40_000 });
  checks.freeSpace = { ms: Date.now() - from, rows: await dialog.getByRole("row").allInnerTexts() };
  await done(dialog, "giai-phong");

  dialog = await command("Tối ưu hiệu năng");
  from = Date.now();
  const sample = dialog.locator(`tr[title$="sfe-thu-ngu.exe" i] input`);
  await sample.waitFor({ timeout: 60_000 });
  // Still listed if an earlier run stopped halfway.
  if (await sample.isChecked()) {
    await sample.click();
    await sleep(3000);
  }
  checks.performance = { ms: Date.now() - from, rows: await dialog.getByRole("row").count(), before: efficient() };
  await sample.click();
  await sleep(3000);
  checks.performance.asleep = efficient();
  await sample.click();
  await sleep(3000);
  checks.performance.unlisted = efficient();
  await sample.click();
  await sleep(3000);
  checks.performance.again = efficient();
  await done(dialog, "hieu-nang");

  await page.getByRole("button", { name: "Bản đồ" }).click();
  await page.getByRole("button", { name: "Theo loại file" }).click();
  dialog = page.getByRole("dialog");
  await dialog.getByRole("row").first().waitFor();
  checks.types = await dialog.getByRole("row").allInnerTexts();
  await page.screenshot({ path: join(shots, "loai-file.png") });
  await dialog.getByRole("button", { name: "Video" }).click();
  await sleep(1000);
  await page.screenshot({ path: join(shots, "ban-do-loc.png") });

  // Close the window as a person would, so the app gets to wake what it put to sleep.
  powershell(`(Get-Process -Id ${app.child.pid}).CloseMainWindow()`);
  await sleep(3000);
  checks.performance.afterExit = efficient();
  checks.exited = app.child.exitCode;
} finally {
  await app.close();
  idle.kill();
  await sleep(500);
  rmSync(exe, { force: true });
  console.log(JSON.stringify(checks, null, 1));
}
const { before, asleep, unlisted, again, afterExit } = checks.performance ?? {};
if ([before, asleep, unlisted, again, afterExit].join() !== "false,true,false,true,false") {
  console.error("KHÔNG ĐẠT: ứng dụng mẫu không ngủ và thức đúng lúc");
  process.exitCode = 1;
}
