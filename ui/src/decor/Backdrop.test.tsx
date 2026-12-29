import { render } from "@testing-library/react";
import { expect, it } from "vitest";
import { ARTS, Backdrop } from "./Backdrop";

const themes = import.meta.glob("../../../themes/*.json", { import: "default", eager: true }) as Record<string, { id: string }>;

it("mỗi theme có sẵn có một hình riêng", () => {
  const ids = Object.values(themes).map((t) => t.id);
  expect(Object.keys(ARTS).sort()).toEqual([...ids].sort());
  expect(new Set(Object.values(ARTS).map((art) => art.line)).size).toBe(ids.length);
  expect(JSON.stringify(ARTS)).not.toMatch(/NaN|undefined/);
});

it("đổi theme thì đổi hình; theme tự viết dùng đường cong", () => {
  const drawn = (id: string) => render(<Backdrop id={id} />).container.innerHTML;
  expect(drawn("savvy-sea")).not.toBe(drawn("dark"));
  expect(drawn("cua-toi")).toBe(drawn("light"));
  expect(drawn("constructor")).toBe(drawn("light"));
});
