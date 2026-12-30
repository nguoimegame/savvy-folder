import { locales, rtl } from "../i18n";

const units = ["KB", "MB", "GB", "TB"];

export function formatSize(bytes: number | null): string {
  if (bytes === null) return "";
  if (bytes < 1024) return `${bytes} B`;
  let value = bytes / 1024;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit++;
  }
  const text = `${value < 10 ? tenths.format(value) : Math.round(value)} ${units[unit]}`;
  // Keep the number before its unit inside RTL text.
  return rtl ? `\u2066${text}\u2069` : text;
}

// Use ASCII digits 0-9 in all locales so numeric columns align and match filenames.
const latin = { numberingSystem: "latn" } as const;
const tenths = new Intl.NumberFormat(locales, { ...latin, minimumFractionDigits: 1, maximumFractionDigits: 1 });
const whole = new Intl.NumberFormat(locales, latin);
/** `1.234.567` */
export const formatCount = (n: number): string => whole.format(n);

// 24-hour clock: adding "PM" does not fit the date column.
const date = new Intl.DateTimeFormat(locales, { ...latin, hourCycle: "h23", day: "2-digit", month: "2-digit", year: "numeric", hour: "2-digit", minute: "2-digit" });
export const formatDate = (ms: number): string => date.format(ms);
/** Date column width: some languages format dates longer ("29. 12. 2026. u 15:47"). */
export const DATE_WIDTH = Math.max(136, formatDate(Date.UTC(2026, 11, 29, 12)).length * 8);

const clock = new Intl.DateTimeFormat(locales, { ...latin, hourCycle: "h23", hour: "2-digit", minute: "2-digit" });
export const formatClock = (ms: number): string => clock.format(ms);
