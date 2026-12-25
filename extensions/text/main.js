import { sfeViewer } from "/_sdk/sfe-viewer.js";

sfeViewer({
  async open(_file, ctx) {
    // textContent: nội dung file không bao giờ được hiểu là HTML.
    document.querySelector("pre").textContent = await ctx.text();
  },
});
