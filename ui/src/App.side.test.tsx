import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import { App } from "./App";
import type { Places } from "./ipc";
import { fakeIpc } from "./listing/fakeIpc";

afterEach(() => localStorage.clear());

const places: Places = { folders: [{ kind: "downloads", name: "Tải xuống", path: "C:\\tai" }], pinned: [], drives: [], wsl: [] };
const start = () => {
  const ipc = fakeIpc(["a.txt"]);
  ipc.places = async () => places;
  return render(<App ipc={ipc} initialPath={"C:\\x"} />);
};
const head = () => screen.getByRole("button", { name: "Thư mục" });
const side = () => screen.getByRole("navigation", { name: "Vị trí" });

it("Mạng và Thùng rác nằm cuối cột trái, sau các thư mục", async () => {
  start();
  await screen.findByRole("button", { name: "Tải xuống" });
  const names = [...side().querySelectorAll(".place, h2")].map((e) => e.textContent);
  expect(names).toEqual(["Home", "Gallery", "Thư mục", "Tải xuống", "Web", "Google Drive", "OneDrive", "Dropbox", "MEGA", "TeraBox", "Mạng", "Thùng rác"]);
});

it("thu gọn một nhóm và lần sau vẫn nhớ", async () => {
  const first = start();
  await screen.findByRole("button", { name: "Tải xuống" });
  fireEvent.click(head());
  expect(head().getAttribute("aria-expanded")).toBe("false");
  expect(screen.queryByRole("button", { name: "Tải xuống" })).toBeNull();
  first.unmount();
  start();
  expect((await screen.findByRole("button", { name: "Thư mục" })).getAttribute("aria-expanded")).toBe("false");
  expect(screen.queryByRole("button", { name: "Tải xuống" })).toBeNull();
  fireEvent.click(head());
  expect(screen.getByRole("button", { name: "Tải xuống" })).toBeTruthy();
});
