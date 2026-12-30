// Launch the real app and drive the compare extension: folders, text files, binary files, copying.
// Run after `cargo build --release --workspace`, with the variables from the verify-app skill set.
import { appendFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launch, sleep } from "./app.mjs";

const root = mkdtempSync(join(tmpdir(), "sfe-compare-"));
const shots = process.argv[2];
const old = new Date("2026-01-02T03:04:05");
const put = (rel, data, time = old) => {
  const path = join(root, rel);
  mkdirSync(join(path, ".."), { recursive: true });
  writeFileSync(path, data);
  utimesSync(path, time, time);
};
const code = Array.from({ length: 3000 }, (_, i) => `const dòng${i} = ${i};`);
const edited = code.with(1500, "const dòng1500 = 'khác';").toSpliced(2000, 2).toSpliced(10, 0, "// thêm");
put("trai/ma/a.js", code.join("\n"));
put("phai/ma/a.js", edited.join("\n"), new Date("2026-02-02T03:04:05"));
put("trai/giong.txt", "như nhau\n");
put("phai/giong.txt", "như nhau\n");
put("trai/lua.txt", "abc");
put("phai/lua.txt", "abd");
put("trai/chi-trai.txt", "x");
put("phai/chi-phai/con.txt", "y");
put("trai/xuong-dong.txt", "a\r\nb");
put("phai/xuong-dong.txt", "a\nb");
put("trai/moc.log", "một\n");
put("phai/moc.log", "một\n");
const wide = (x) => `{"a":"${"x".repeat(5_000_000)}","b":${x},"c":"${"y".repeat(100_000)}"}`;
put("trai/dai.json", wide(1));
put("phai/dai.json", wide(2));
const tall = Array.from({ length: 2_000_000 }, (_, i) => i % 1_000_000);
put("trai/nhieu-dong.txt", tall.join("\n"));
put("phai/nhieu-dong.txt", tall.with(-2, "cuối").join("\n"));
put("trai/may.bin", Buffer.from([1, 0, 2, 3]));
put("phai/may.bin", Buffer.from([1, 0, 9, 3, 4]));

const problems = [];
const expect = (what, ok) => {
  console.log(`${ok ? "đạt" : "HỎNG"}  ${what}`);
  if (!ok) problems.push(what);
};
const app = await launch(["--open", root], { SFE_DATA_DIR: join(root, "..", `sfe-compare-data-${process.pid}`) });
try {
  const { page } = app;
  page.setDefaultTimeout(8000);
  const inside = page.frameLocator(".compare iframe");
  const note = inside.locator("#note");
  const shoot = async (name) => shots && page.screenshot({ path: join(shots, `${name}.png`) });
  await page.getByText("trai", { exact: true }).first().click();
  await page.getByText("phai", { exact: true }).first().click({ modifiers: ["Control"] });
  await page.getByText("phai", { exact: true }).first().click({ button: "right" });
  await page.getByRole("menuitem", { name: "So sánh hai mục đang chọn" }).click();

  const row = (name) => inside.getByRole("treeitem").filter({ hasText: name });
  await row("a.js").waitFor();
  await shoot("thu-muc");
  expect("lua.txt cùng cỡ, cùng giờ: chưa thấy khác", (await row("lua.txt").innerText()).includes("="));
  await inside.getByText("So nội dung").click();
  await row("lua.txt").getByText("Khác nhau").waitFor();
  expect("so nội dung thấy lua.txt khác", true);
  await inside.getByText("Chỉ chỗ khác nhau").click();
  expect("lọc ẩn file giống", (await row("giong.txt").count()) === 0);

  await row("a.js").dblclick();
  await inside.getByText("Khác nhau: 3").waitFor();
  await page.keyboard.press("F8");
  await page.keyboard.press("F8");
  await inside.locator("mark", { hasText: "khác" }).waitFor();
  const [a, b] = await inside.locator(".pane").evaluateAll((panes) => panes.map((p) => p.scrollTop));
  expect("F8 tới chỗ sửa, hai bên cuộn cùng nhau", a > 1000 && a === b);
  await shoot("van-ban");
  await page.keyboard.press("Escape");
  await row("a.js").waitFor();
  expect("Esc về thư mục, còn giữ bộ lọc", (await row("giong.txt").count()) === 0);

  await row("may.bin").dblclick();
  await note.getByText("byte thứ 2").waitFor();
  await page.keyboard.press("Escape");
  await row("xuong-dong.txt").dblclick();
  await note.getByText("Chữ giống nhau, nhưng hai file không giống hệt").waitFor();
  expect("nói rõ khi chỉ khác cách xuống dòng", true);
  await page.keyboard.press("Escape");

  await row("dai.json").dblclick();
  await inside.locator("mark", { hasText: /^2$/ }).waitFor();
  expect("file một dòng 5 MB: thấy ngay chỗ khác", true);
  await page.keyboard.press("Escape");
  await row("nhieu-dong.txt").dblclick();
  await inside.getByText("Khác nhau: 1").waitFor();
  await page.keyboard.press("F8");
  await inside.locator("mark", { hasText: "cuối" }).waitFor();
  const seen = await inside.locator("mark", { hasText: "cuối" }).evaluate((e) => {
    const [mark, pane] = [e, e.closest(".pane")].map((x) => x.getBoundingClientRect());
    return mark.top >= pane.top && mark.bottom <= pane.bottom;
  });
  expect("2 triệu dòng: F8 tới được dòng gần cuối", seen);
  await page.keyboard.press("Escape");
  appendFileSync(join(root, "phai/moc.log"), "hai\n");
  await inside.getByText("Chỉ chỗ khác nhau").click();
  await row("moc.log").dblclick();
  await inside.locator(".row.changed, .row.missing").first().waitFor();
  expect("file dài thêm sau khi liệt kê: vẫn thấy khác", !(await note.innerText()).includes("giống"));
  await page.keyboard.press("Escape");
  await inside.getByText("Chỉ chỗ khác nhau").click();

  await row("chi-trai.txt").click();
  await inside.getByRole("button", { name: "Chép sang phải ▶" }).click();
  const confirm = page.getByRole("dialog", { name: "Chép sang phải 1 ▶" });
  await confirm.waitFor();
  expect("hộp hỏi ghi tên file sẽ chép", (await confirm.innerText()).includes("chi-trai.txt"));
  expect("chưa bấm đồng ý thì chưa chép", !existsSync(join(root, "phai/chi-trai.txt")));
  await shoot("hoi-chep");
  await confirm.getByRole("button", { name: "Sao chép" }).click();
  await row("chi-trai.txt").waitFor({ state: "detached" });
  expect("đã chép sang phải", readFileSync(join(root, "phai/chi-trai.txt"), "utf8") === "x");
  await inside.locator(".pane").press("Escape");
  await page.locator(".compare").waitFor({ state: "detached" });
  expect("Esc trong extension đóng hộp thoại", true);
} catch (error) {
  problems.push(error.message.split("\n").slice(0, 3).join(" "));
  if (shots) await app.page.screenshot({ path: join(shots, "loi.png") }).catch(() => {});
} finally {
  await app.close();
  await sleep(500);
  for (const dir of [root, join(root, "..", `sfe-compare-data-${process.pid}`)]) rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}
console.log(problems.length ? `\nLỖI:\n  ${problems.join("\n  ")}` : "\nMọi bước đạt");
process.exit(problems.length ? 1 : 0);
