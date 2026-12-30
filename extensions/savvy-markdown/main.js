import { sfeViewer } from "/_sdk/sfe-viewer.js";
import { highlight } from "/savvy-code/highlight.js";
import { render } from "./render.js";

sfeViewer({
  async open(_file, ctx) {
    const { node, codes } = render(await ctx.text());
    document.querySelector("main").replaceChildren(node);
    // One block per turn: a broken or slow block does not stall the ones after it.
    for (const { element, text, lang } of codes) setTimeout(() => highlight(element, text, lang), 0);
  },
});
