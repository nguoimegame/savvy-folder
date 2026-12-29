// Chép thư viện của các trình xem có sẵn từ ui/node_modules vào extensions/, vì khung cách ly không có mạng.
// Chạy sau khi đổi phiên bản trong ui/package.json. Test `builtin.test.js` báo nếu quên.
import { readFileSync, writeFileSync } from "node:fs";

const files = {
  "@highlightjs/cdn-assets/es/highlight.min.js": "savvy-code/vendor/highlight.min.js",
  "@highlightjs/cdn-assets/es/languages/dos.min.js": "savvy-code/vendor/dos.min.js",
  "@highlightjs/cdn-assets/es/languages/powershell.min.js": "savvy-code/vendor/powershell.min.js",
  "marked/lib/marked.esm.js": "savvy-markdown/vendor/marked.esm.js",
};
for (const [from, to] of Object.entries(files)) {
  // File source map không được chép theo, nên bỏ dòng trỏ tới nó.
  const code = readFileSync(new URL(`../ui/node_modules/${from}`, import.meta.url), "utf8").replace(/\n\/\/# sourceMappingURL=.*\s*$/, "\n");
  writeFileSync(new URL(`../extensions/${to}`, import.meta.url), code);
}
