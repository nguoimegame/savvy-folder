import { msg } from "../i18n";

/** Group title for a time, with the same boundaries as "Group by Date modified" (`groups.rs`). */
export function dayTitle(ms: number, now: number): string {
  const at = new Date(now);
  const [year, month, day] = [at.getFullYear(), at.getMonth(), at.getDate()];
  /** Days since Monday. */
  const weekday = (at.getDay() + 6) % 7;
  // `Date` accepts out-of-range days and months, and lands on midnight across clock changes.
  const since: [Date, string][] = [
    [new Date(year, month, day), msg("Hôm nay")],
    [new Date(year, month, day - 1), msg("Hôm qua")],
    [new Date(year, month, day - weekday), msg("Đầu tuần này")],
    [new Date(year, month, day - weekday - 7), msg("Tuần trước")],
    [new Date(year, month, 1), msg("Đầu tháng này")],
    [new Date(year, month - 1, 1), msg("Tháng trước")],
    [new Date(year, 0, 1), msg("Đầu năm nay")],
  ];
  return since.find(([from]) => ms >= from.getTime())?.[1] ?? msg("Cũ hơn");
}
