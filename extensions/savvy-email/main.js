import { sfeViewer } from "/_sdk/sfe-viewer.js";
import { loadWords } from "/_sdk/words.js";
import { cleanHtml } from "./html.js";
import PostalMime from "./vendor/postal-mime.js";

const person = ({ name, address, group }) => (group ? `${name}: ${group.map(person).join(", ")}` : name && address ? `${name} <${address}>` : name || address || "");
const size = (bytes, lang) => {
  const [value, unit] = bytes < 1024 ? [bytes, "B"] : bytes < 1048576 ? [bytes / 1024, "KB"] : [bytes / 1048576, "MB"];
  return `${value.toLocaleString(lang, { maximumFractionDigits: 1 })} ${unit}`;
};
/** Render embedded `cid:` images; external ones show by name only (sandbox frame has no network). */
const imageFrom = (attachments, drawn) => (src, alt) => {
  const id = /^cid:(.+)$/i.exec(src)?.[1];
  // `cid:` URLs may be percent-encoded like %40, whereas `Content-ID` is not.
  const found = id && attachments.find((a) => a.mimeType.startsWith("image/") && [id, unescape(id)].includes(a.contentId?.replace(/^<|>$/g, "")));
  if (found) drawn.add(found);
  if (found || /^data:image\//i.test(src)) {
    const img = document.createElement("img");
    img.src = found ? URL.createObjectURL(new Blob([found.content], { type: found.mimeType })) : src;
    img.alt = alt;
    return img;
  }
  // External images without alt text are usually 1-pixel tracking pixels.
  if (!alt.trim()) return null;
  const span = document.createElement("span");
  span.className = "picture";
  span.textContent = alt;
  span.title = src;
  return span;
};

sfeViewer({
  async open(_file, ctx) {
    const mail = await PostalMime.parse(await ctx.readAll());
    const say = await loadWords("savvy-email", ctx.lang);
    document.querySelector("h1").textContent = mail.subject || say("none");
    const date = mail.date && !Number.isNaN(Date.parse(mail.date)) ? new Date(mail.date).toLocaleString(ctx.lang, { dateStyle: "full", timeStyle: "short" }) : mail.date;
    const rows = [
      [say("from"), mail.from && person(mail.from)],
      [say("to"), mail.to?.map(person).join(", ")],
      [say("cc"), mail.cc?.map(person).join(", ")],
      [say("date"), date],
    ];
    for (const [label, value] of rows) {
      if (!value) continue;
      const [dt, dd] = [document.createElement("dt"), document.createElement("dd")];
      dt.textContent = label;
      dd.textContent = value;
      document.querySelector("dl").append(dt, dd);
    }

    const main = document.querySelector("main");
    const drawn = new Set();
    if (mail.html) {
      const page = new DOMParser().parseFromString(mail.html, "text/html");
      // The sandbox frame cannot open external pages: hover to see the link's real URL.
      const { node } = cleanHtml(page.body, { image: imageFrom(mail.attachments, drawn), link: (a, href) => (a.title = href) });
      main.append(node);
    } else {
      main.className = "plain";
      main.textContent = mail.text ?? "";
    }

    for (const file of mail.attachments) {
      // Images already shown in the message are not listed again. Other images must still be listed,
      // even if the message marks them as inline parts.
      if (drawn.has(file)) continue;
      const [li, note] = [document.createElement("li"), document.createElement("span")];
      note.textContent = ` ${size(file.content.byteLength ?? file.content.length, ctx.lang)}`;
      li.append(file.filename || file.mimeType, note);
      document.querySelector("#files").append(li);
    }
  },
});
