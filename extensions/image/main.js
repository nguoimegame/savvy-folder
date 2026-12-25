import { sfeViewer } from "/_sdk/sfe-viewer.js";

sfeViewer({
  async open(file, ctx) {
    const bytes = await ctx.readAll();
    if (bytes.length < file.size) throw new Error("Ảnh quá lớn để xem.");
    // SVG cần đúng kiểu mới vẽ được; trong <img> script của nó không chạy.
    const type = file.ext === "svg" ? "image/svg+xml" : "";
    const img = document.querySelector("img");
    img.alt = file.name;
    img.src = URL.createObjectURL(new Blob([bytes], { type }));
    await img.decode();
  },
});
