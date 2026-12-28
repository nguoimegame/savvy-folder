import { expect, it } from "vitest";
import { combo, translate } from "./hotkeys";

const press = (key: string, mods: { ctrlKey?: boolean; shiftKey?: boolean; altKey?: boolean } = {}) => ({ key, ctrlKey: false, shiftKey: false, altKey: false, ...mods });

it("chữ trơn và Tab không làm phím tắt được", () => {
  expect(combo(press("a"))).toBeNull();
  expect(combo(press("Tab", { ctrlKey: true }))).toBeNull();
  expect(combo(press("t", { ctrlKey: true, shiftKey: true }))).toBe("Ctrl+Shift+T");
  expect(combo(press("F5"))).toBe("F5");
});

it("phím mới chạy lệnh cũ, phím cũ hết tác dụng", () => {
  const keys = { newTab: "Alt+T" };
  expect(translate(press("t", { altKey: true }), keys)).toEqual(press("t", { ctrlKey: true }));
  expect(translate(press("t", { ctrlKey: true }), keys)).toBeNull();
  const other = press("w", { ctrlKey: true });
  expect(translate(other, keys)).toBe(other);
});
