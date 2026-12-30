// Launch the real app with two malicious extensions in tests/fixtures and verify nothing leaks.
// Run after `cargo build --release -p savvyfolder -p sfe-shell`.
import { createSocket } from "node:dgram";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { launch, sleep } from "./app.mjs";

const host = "127.0.0.1";
const root = mkdtempSync(join(tmpdir(), "sfe-sandbox-"));
const [data, files] = [join(root, "data"), join(root, "files")];
mkdirSync(files, { recursive: true });
for (const id of ["ext-hostile", "ext-hang"]) {
  cpSync(fileURLToPath(new URL(`../tests/fixtures/${id}`, import.meta.url)), join(data, "extensions", id), { recursive: true });
}

// Each leak vector gets its own port so we know exactly which path leaked.
const tcpNames = ["fetch", "websocket", "beacon", "img", "script", "stylesheet", "prefetch", "preconnect", "window-open", "top-navigation", "ping", "webrtc-tcp", "self-navigation"];
const udpNames = ["webrtc-udp"];
const names = (list) => list.flatMap((n) => (n === "self-navigation" ? [n] : [n, `iframe-${n}`]));
const hits = new Map();
const hit = (name) => hits.set(name, (hits.get(name) ?? 0) + 1);
const ports = {};
const servers = [];
for (const name of names(tcpNames)) {
  const server = createServer((socket) => {
    hit(name);
    socket.on("error", () => {});
    socket.end("HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: 0\r\n\r\n");
  });
  await new Promise((resolve) => server.listen(0, host, resolve));
  ports[name] = server.address().port;
  servers.push(server);
}
for (const name of names(udpNames)) {
  const socket = createSocket("udp4");
  socket.on("message", () => hit(name));
  await new Promise((resolve) => socket.bind(0, host, resolve));
  ports[name] = socket.address().port;
  servers.push(socket);
}
writeFileSync(join(files, "1.hostile"), JSON.stringify({ host, ports }));
writeFileSync(join(files, "2.hang"), "x");
writeFileSync(join(files, "3.khac"), "x");

const problems = [];
const app = await launch(["--open", files], { SFE_DATA_DIR: data });
try {
  const { page } = app;
  await page.waitForSelector("text=1.hostile");
  await page.evaluate(() => addEventListener("message", (e) => e.data?.hostile && (window.__hostile = e.data.hostile)));
  await page.click("text=1.hostile");
  await page.waitForFunction(() => window.__hostile, null, { timeout: 12000 });
  const results = await page.evaluate(() => window.__hostile);
  await sleep(2000);
  console.log("Kết quả từng cách, nhìn từ trong extension:");
  for (const [name, result] of Object.entries(results)) console.log(`  ${name.padEnd(34)} ${result}`);

  // If the child iframe does not report in, "no leak" from it proves nothing.
  if (!Object.keys(results).some((k) => k.startsWith("iframe-con "))) problems.push("iframe con không chạy được bài thử");

  const settings = join(data, "settings.json");
  if (existsSync(settings) && readFileSync(settings, "utf8").includes("pwned")) problems.push("gọi được lệnh của app (set_theme)");
  for (const [name, count] of hits) problems.push(`mạng: ${name} tới máy chủ ${count} lần`);
  for (const name of ["parent-document", "localStorage", "tauri-invoke", "tauri-invoke-parent"]) {
    for (const key of [name, `iframe-con ${name}`]) if (results[key]?.startsWith("chạy được")) problems.push(`${key}: ${results[key]}`);
  }
  if (!page.url().startsWith("http://tauri.localhost")) problems.push("trang của app bị chuyển đi: " + page.url());

  // Control check: the main frame can call set_theme, so if an extension could, it would be caught
  // above.
  await page.evaluate(() => window.__TAURI_INTERNALS__.invoke("set_theme", { id: "doi-chung" }));
  if (!readFileSync(settings, "utf8").includes("doi-chung")) problems.push("đối chứng hỏng: không thấy lệnh từ khung chính");

  await page.click("text=2.hang");
  await page.waitForSelector("iframe");
  await sleep(1000); // viewer entered an infinite loop
  const before = Date.now();
  await page.click("text=3.khac", { timeout: 4000 });
  await page.waitForSelector('[aria-selected="true"]:has-text("3.khac")', { timeout: 4000 });
  const reaction = Date.now() - before;
  console.log(`\nĐang treo, bấm dòng khác phản hồi sau ${reaction} ms`);
  if (reaction >= 500) problems.push(`app phản hồi chậm khi trình xem treo: ${reaction} ms`);
  await page.click("text=2.hang");
  await page.waitForSelector("text=Trình xem không phản hồi.", { timeout: 8000 });
  console.log("Sau 5 giây khung xem báo: Trình xem không phản hồi.");
} catch (error) {
  problems.push(error.message.split("\n")[0]);
} finally {
  await app.close();
  servers.forEach((s) => s.close());
  await sleep(500);
  rmSync(root, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}
console.log(problems.length ? `\nLỌT/LỖI (${problems.length}):\n  ${problems.join("\n  ")}` : "\n0 lọt, app vẫn phản hồi");
process.exit(problems.length ? 1 : 0);
