// Đưa thư viện của các trình xem có sẵn từ ui/node_modules vào extensions/, vì khung cách ly không có mạng.
// Chạy sau khi đổi phiên bản trong ui/package.json. Test `builtin.test.js` báo nếu quên.
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const modules = new URL("../ui/node_modules/", import.meta.url);
const extensions = new URL("../extensions/", import.meta.url);

/** Đã là một file ES module: chép nguyên. */
const copies = {
  "@highlightjs/cdn-assets/es/highlight.min.js": "savvy-code/vendor/highlight.min.js",
  "@highlightjs/cdn-assets/es/languages/dos.min.js": "savvy-code/vendor/dos.min.js",
  "@highlightjs/cdn-assets/es/languages/powershell.min.js": "savvy-code/vendor/powershell.min.js",
  "marked/lib/marked.esm.js": "savvy-markdown/vendor/marked.esm.js",
  "libheif-js/libheif-wasm/libheif-bundle.mjs": "savvy-photo/vendor/libheif.js",
};
for (const [from, to] of Object.entries(copies)) {
  // File source map không được chép theo, nên bỏ dòng trỏ tới nó.
  const code = readFileSync(new URL(from, modules), "utf8").replace(/\n\/\/# sourceMappingURL=.*\s*$/, "\n");
  writeFileSync(new URL(to, extensions), code);
}

/** Nhiều file hoặc CommonJS: gói phần cần dùng thành một file. */
const bundles = [
  {
    name: "three",
    to: "savvy-3d/vendor/three.js",
    code: `export { Box3, DirectionalLight, Group, HemisphereLight, Mesh, MeshStandardMaterial, PerspectiveCamera, Scene, Vector3, WebGLRenderer } from "three";
export { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
export { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js";
export { OBJLoader } from "three/examples/jsm/loaders/OBJLoader.js";
export { STLLoader } from "three/examples/jsm/loaders/STLLoader.js";`,
  },
  { name: "utif2", to: "savvy-photo/vendor/utif.js", code: `export { default } from "utif2";` },
  { name: "sql.js", to: "savvy-sqlite/vendor/sql.js", code: `export { default } from "sql.js/dist/sql-wasm-inline.js";` },
  { name: "postal-mime", to: "savvy-email/vendor/postal-mime.js", code: `export { default } from "postal-mime";` },
];
const { rolldown } = await import(new URL("rolldown/dist/index.mjs", modules));
for (const { name, to, code } of bundles) {
  const { version, license } = createRequire(import.meta.url)(fileURLToPath(new URL(`${name}/package.json`, modules)));
  const bundle = await rolldown({
    input: "entry",
    platform: "browser",
    resolve: { modules: [fileURLToPath(modules)], alias: { fs: false, path: false, crypto: false, "node:fs": false, "node:path": false, "node:crypto": false } },
    plugins: [{ name: "entry", resolveId: (id) => (id === "entry" ? "\0entry" : null), load: (id) => (id === "\0entry" ? code : null) }],
  });
  const { output } = await bundle.generate({ format: "esm", minify: true, codeSplitting: false });
  if (output.length !== 1) throw new Error(`${name}: phải gói thành một file`);
  writeFileSync(new URL(to, extensions), `/*! ${name} ${version} | ${license} */\n${output[0].code}`);
}
