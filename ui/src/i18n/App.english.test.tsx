import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { LANGS } from "./langs";

const VIETNAMESE = /[àáảãạăắằẳẵặâấầẩẫậđèéẻẽẹêếềểễệìíỉĩịòóỏõọôốồổỗộơớờởỡợùúủũụưứừửữựỳýỷỹỵ]/i;

/** All text visible to users or read by screen readers. */
function visible() {
  const found = [document.body.textContent ?? ""];
  for (const element of document.querySelectorAll("*"))
    for (const name of ["aria-label", "title", "placeholder", "alt"]) found.push(element.getAttribute(name) ?? "");
  // Language names are always written in their own language.
  return LANGS.reduce((text, [, name]) => text.replaceAll(name, ""), found.join("\n")).split("\n").filter((line) => VIETNAMESE.test(line));
}

it("chọn tiếng Anh thì màn hình chính, bảng lệnh và Cài đặt không còn chữ Việt", async () => {
  localStorage.setItem("sfe.lang", '"en"');
  vi.resetModules();
  const { App } = await import("../App");
  const { fakeIpc } = await import("../listing/fakeIpc");
  render(<App ipc={fakeIpc(["a.txt", "b.zip"])} initialPath={"C:\\x"} />);
  await screen.findByText("a.txt");
  expect(visible()).toEqual([]);
  fireEvent.keyDown(window, { key: "P", ctrlKey: true, shiftKey: true });
  expect(visible()).toEqual([]);
  fireEvent.keyDown(document.activeElement!, { key: "Escape" });
  fireEvent.click(screen.getByRole("button", { name: "Settings" }));
  for (const tab of screen.getAllByRole("tab")) {
    fireEvent.click(tab);
    expect(visible()).toEqual([]);
  }
});
