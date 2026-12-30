/** Strings for built-in viewers, one file per language under `words/`. */
const load = (lang) => import(`./words/${lang}.js`).then((file) => file.default, () => undefined);

/** `say(key, ...values)` for viewer `id`. Falls back to base language (`fr-CA` → `fr`), then English. */
export async function loadWords(id, lang) {
  const tables = [];
  for (let code = lang; code; code = code.slice(0, Math.max(0, code.lastIndexOf("-")))) tables.push((await load(code))?.[id]);
  tables.push((await load("en"))[id]);
  return (key, ...values) => {
    const text = tables.find((table) => table && Object.hasOwn(table, key))?.[key];
    return text?.replace(/\{(\d+)\}/g, (_, i) => values[i]);
  };
}
