// Tô màu cú pháp, dùng chung cho trình xem Mã nguồn và Markdown.
import hljs from "./vendor/highlight.min.js";
import dos from "./vendor/dos.min.js";
import powershell from "./vendor/powershell.min.js";

hljs.registerLanguage("dos", dos);
hljs.registerLanguage("powershell", powershell);

/** Đuôi file mà highlight.js không tự nhận ra. */
const languages = new Map(Object.entries({
  json5: "json", jsonl: "json", xaml: "xml", vue: "xml", svelte: "xml", htm: "xml",
  cfg: "ini", conf: "ini", properties: "ini", psm1: "powershell", psd1: "powershell",
}));
/** Dài hơn thế này thì để chữ thường: tô màu mất nhiều giây. */
const LIMIT = 300_000;
/** Chuỗi chữ liền quá dài (base64, dữ liệu nhúng) làm thời gian tô tăng theo bình phương. */
const LONG_RUN = /[\w$]{1000}/;

export const languageOf = (name) => {
  const language = languages.get(name) ?? name;
  return hljs.getLanguage(language) ? language : undefined;
};

/** Tô màu `text` vào `element`. Không biết ngôn ngữ hoặc quá dài thì giữ nguyên chữ đang có. */
export function highlight(element, text, name) {
  const language = languageOf(name);
  if (!language || text.length > LIMIT || LONG_RUN.test(text)) return;
  // highlight.js đã đổi `<`, `&` trong nội dung thành ký tự an toàn; chỉ thẻ <span> là của nó.
  element.innerHTML = hljs.highlight(text, { language, ignoreIllegals: true }).value;
}
