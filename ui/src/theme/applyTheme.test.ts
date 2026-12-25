import { expect, it } from "vitest";
import dark from "../../../themes/dark.json";
import type { Theme } from "../ipc";
import { applyTheme } from "./applyTheme";

it("đặt đủ 18 biến CSS và color-scheme", () => {
  const root = document.createElement("div");
  applyTheme(root, dark as Theme);
  for (const [token, value] of Object.entries(dark.tokens)) expect(root.style.getPropertyValue(`--${token}`)).toBe(value);
  expect(Object.keys(dark.tokens)).toHaveLength(18);
  expect(root.style.colorScheme).toBe("dark");
  expect(root.dataset.appearance).toBe("dark");
});
