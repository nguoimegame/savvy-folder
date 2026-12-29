import { sfeViewer } from "/_sdk/sfe-viewer.js";
import { cleanHtml } from "./html.js";
import PostalMime from "./vendor/postal-mime.js";

const words = {
  vi: { from: "Từ", to: "Đến", cc: "Cc", date: "Ngày", none: "(Không có tiêu đề)" },
  en: { from: "From", to: "To", cc: "Cc", date: "Date", none: "(No subject)" },
};

const person = ({ name, address, group }) => (group ? `${name}: ${group.map(person).join(", ")}` : name && address ? `${name} <${address}>` : name || address || "");
const size = (bytes, lang) => {
  const [value, unit] = bytes < 1024 ? [bytes, "B"] : bytes < 1048576 ? [bytes / 1024, "KB"] : [bytes / 1048576, "MB"];
  return `${value.toLocaleString(lang, { maximumFractionDigits: 1 })} ${unit}`;
};
/** Ảnh `cid:` nằm trong thư thì vẽ; ảnh ở ngoài thì chỉ ghi tên, vì khung cách ly không có mạng. */
const imageFrom = (attachments) => (src, alt) => {
  const id = /^cid:(.+)$/i.exec(src)?.[1];
  const found = id && attachments.find((a) => a.contentId?.replace(/^<|>$/g, "") === id && a.mimeType.startsWith("image/"));
  if (found || /^data:image\//i.test(src)) {
    const img = document.createElement("img");
    img.src = found ? URL.createObjectURL(new Blob([found.content], { type: found.mimeType })) : src;
    img.alt = alt;
    return img;
  }
  // Ảnh ngoài không có chữ thay thế thường là ảnh theo dõi 1 điểm.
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
    const say = words[ctx.lang] ?? words.vi;
    document.querySelector("h1").textContent = mail.subject || say.none;
    const date = mail.date && !Number.isNaN(Date.parse(mail.date)) ? new Date(mail.date).toLocaleString(ctx.lang, { dateStyle: "full", timeStyle: "short" }) : mail.date;
    const rows = [
      [say.from, mail.from && person(mail.from)],
      [say.to, mail.to?.map(person).join(", ")],
      [say.cc, mail.cc?.map(person).join(", ")],
      [say.date, date],
    ];
    for (const [label, value] of rows) {
      if (!value) continue;
      const [dt, dd] = [document.createElement("dt"), document.createElement("dd")];
      dt.textContent = label;
      dd.textContent = value;
      document.querySelector("dl").append(dt, dd);
    }

    const main = document.querySelector("main");
    if (mail.html) {
      const page = new DOMParser().parseFromString(mail.html, "text/html");
      // Khung cách ly không mở được trang ngoài: rê chuột để xem địa chỉ thật của link.
      const { node } = cleanHtml(page.body, { image: imageFrom(mail.attachments), link: (a, href) => (a.title = href) });
      main.append(node);
    } else {
      main.className = "plain";
      main.textContent = mail.text ?? "";
    }

    for (const file of mail.attachments) {
      if (file.related && file.mimeType.startsWith("image/")) continue;
      const [li, note] = [document.createElement("li"), document.createElement("span")];
      note.textContent = ` ${size(file.content.byteLength ?? file.content.length, ctx.lang)}`;
      li.append(file.filename || file.mimeType, note);
      document.querySelector("#files").append(li);
    }
  },
});
