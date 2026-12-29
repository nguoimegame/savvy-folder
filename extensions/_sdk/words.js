/** Chữ của các trình xem có sẵn, mỗi ngôn ngữ một file trong `words/`. */
const load = (lang) => import(`./words/${lang}.js`).then((file) => file.default, () => undefined);

/** Hàm `say(khóa, ...giá trị)` cho trình xem `id`. Thiếu câu thì dùng ngôn ngữ gốc (`fr-CA` → `fr`), rồi tiếng Anh. */
export async function loadWords(id, lang) {
  const tables = [];
  for (let code = lang; code; code = code.slice(0, Math.max(0, code.lastIndexOf("-")))) tables.push((await load(code))?.[id]);
  tables.push((await load("en"))[id]);
  return (key, ...values) => {
    const text = tables.find((table) => table && Object.hasOwn(table, key))?.[key];
    return text?.replace(/\{(\d+)\}/g, (_, i) => values[i]);
  };
}
