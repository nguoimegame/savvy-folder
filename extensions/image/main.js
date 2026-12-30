import { sfeViewer } from "/_sdk/sfe-viewer.js";

sfeViewer({
  async open(file, ctx) {
    const bytes = await ctx.readAll();
    if (bytes.length < file.size) throw new Error("Ảnh quá lớn để xem.");
    // SVG needs the exact MIME type to render; inside an <img>, its scripts do not run.
    const type = file.ext === "svg" ? "image/svg+xml" : "";
    const img = document.querySelector("img");
    img.alt = file.name;
    img.src = URL.createObjectURL(new Blob([bytes], { type }));
    await img.decode();
  },
});
