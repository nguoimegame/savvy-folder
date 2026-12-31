import { expect, it } from "vitest";
import { dayTitle } from "./days";

it("chia nhóm theo ngày mở, tuần bắt đầu từ thứ Hai", () => {
  // Thursday, 2026-12-31.
  const now = new Date(2026, 11, 31, 9).getTime();
  const title = (month: number, day: number, year = 2026) => dayTitle(new Date(year, month - 1, day, 23, 59).getTime(), now);
  expect([title(12, 31), title(12, 30), title(12, 28), title(12, 27), title(12, 21), title(12, 20), title(11, 30), title(1, 1), title(12, 31, 2025)]).toEqual([
    "Hôm nay", "Hôm qua", "Đầu tuần này", "Tuần trước", "Tuần trước", "Đầu tháng này", "Tháng trước", "Đầu năm nay", "Cũ hơn",
  ]);
});
