import { t } from "../i18n";

/** An item being renamed, in table order. */
export interface RenameItem {
  id: number;
  name: string;
  folder: boolean;
  modifiedMs: number;
}

export interface RenameRule {
  /** `{name}`, `{n}` (more n's for zero padding), `{date}` is the modified date. */
  pattern: string;
  find: string;
  replace: string;
  regex: boolean;
  start: number;
  letters: "keep" | "lower" | "upper" | "title";
}

const day = (ms: number) => {
  const d = new Date(ms);
  const two = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
};

const CASES = {
  keep: (s: string) => s,
  lower: (s: string) => s.toLocaleLowerCase("vi"),
  upper: (s: string) => s.toLocaleUpperCase("vi"),
  title: (s: string) => s.toLocaleLowerCase("vi").replace(/(^|[\s._(-])(\p{L})/gu, (_, before, letter) => before + letter.toLocaleUpperCase("vi")),
};

/** New name for each item; if `error` is set, the plan cannot be applied. */
export function planNames(items: RenameItem[], rule: RenameRule): { names: string[]; error: string } {
  let find: RegExp | undefined;
  if (rule.find) {
    try {
      find = new RegExp(rule.regex ? rule.find : rule.find.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "giu");
    } catch {
      return { names: items.map((i) => i.name), error: t("Biểu thức regex viết sai.") };
    }
  }
  const names = items.map((item, at) => {
    // Keep the extension intact: changing it by mistake makes the file unopenable.
    const dot = item.folder ? -1 : item.name.lastIndexOf(".");
    const ext = dot > 0 ? item.name.slice(dot) : "";
    let stem = item.name.slice(0, item.name.length - ext.length);
    // When not using regex, the replacement text is taken literally, including `$`.
    if (find) stem = rule.regex ? stem.replace(find, rule.replace) : stem.replace(find, () => rule.replace);
    const filled = rule.pattern.replace(/\{(name|date|n+)\}/g, (_, token: string) =>
      token === "name" ? stem : token === "date" ? day(item.modifiedMs) : String(rule.start + at).padStart(token.length, "0"),
    );
    return filled ? CASES[rule.letters](filled) + ext : "";
  });
  const bad = names.find((n) => /[\\/:*?"<>|]|[. ]$/.test(n));
  const error = names.some((n) => !n)
    ? t("Có tên bị trống.")
    : bad !== undefined
      ? t("Tên “{0}” không dùng được.", bad)
      : new Set(names.map((n) => n.toLowerCase())).size < names.length
        ? t("Có tên bị trùng nhau.")
        : "";
  return { names, error };
}
