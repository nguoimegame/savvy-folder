// Syntax highlighting, shared by the Code and Markdown viewers.
import hljs from "./vendor/highlight.min.js";
import dos from "./vendor/dos.min.js";
import powershell from "./vendor/powershell.min.js";

hljs.registerLanguage("dos", dos);
hljs.registerLanguage("powershell", powershell);

/** File extensions highlight.js does not auto-detect. */
const languages = new Map(Object.entries({
  json5: "json", xaml: "xml", vue: "xml", svelte: "xml", htm: "xml",
  cfg: "ini", conf: "ini", properties: "ini", psm1: "powershell", psd1: "powershell",
}));
/** Longer than this, leave as plain text: highlighting takes several seconds. */
const LIMIT = 300_000;
/** Overly long unbroken runs (base64, embedded data) make highlighting time grow quadratically. */
const LONG_RUN = /[\w$]{1000}/;

export const languageOf = (name) => {
  const language = languages.get(name) ?? name;
  return hljs.getLanguage(language) ? language : undefined;
};

/** Highlights `text` into `element`. Leaves existing text as-is if the language is unknown or `text` is too long. */
export function highlight(element, text, name) {
  const language = languageOf(name);
  if (!language || text.length > LIMIT || LONG_RUN.test(text)) return;
  // highlight.js already escaped `<` and `&` in the content; only its own <span> tags are raw HTML.
  element.innerHTML = hljs.highlight(text, { language, ignoreIllegals: true }).value;
}
