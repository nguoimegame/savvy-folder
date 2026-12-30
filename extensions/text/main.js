import { sfeViewer } from "/_sdk/sfe-viewer.js";

sfeViewer({
  async open(_file, ctx) {
    // textContent: file contents are never interpreted as HTML.
    document.querySelector("pre").textContent = await ctx.text();
  },
});
