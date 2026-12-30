import { sfeViewer } from "/_sdk/sfe-viewer.js";
import { highlight } from "./highlight.js";

const LONG_LINE = 1000;

sfeViewer({
  async open(file, ctx) {
    const text = (await ctx.text()).replace(/\r\n?/g, "\n").replace(/\n$/, "");
    const lines = text.split("\n");
    const code = document.querySelector("#code");
    code.textContent = text;
    document.querySelector("#lines").textContent = lines.map((_, i) => i + 1).join("\n");
    document.querySelector("main").classList.toggle("long", lines.some((line) => line.length > LONG_LINE));
    // Show plain text first, highlight afterward.
    setTimeout(() => highlight(code, text, file.ext.toLowerCase()), 0);
  },
});
