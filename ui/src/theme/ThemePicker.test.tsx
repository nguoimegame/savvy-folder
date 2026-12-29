import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import type { Theme, ThemeList } from "../ipc";
import { fakeIpc } from "../listing/fakeIpc";
import { ThemePicker } from "./ThemePicker";

const theme = (id: string, name: string, appearance: Theme["appearance"], bg: string): Theme => ({ id, name, appearance, tokens: { bg } });
const light = theme("light", "Sáng", "light", "#ffffff");
const dark = theme("dark", "Tối", "dark", "#000000");

function ipcWith(list: Partial<ThemeList>) {
  const ipc = fakeIpc([]);
  const state: ThemeList = { selected: "system", themes: [light, dark], problems: [], ...list };
  ipc.themes = async () => structuredClone(state);
  return Object.assign(ipc, { state, setTheme: vi.fn(async (id: string) => void (state.selected = id)) });
}
const bg = () => document.documentElement.style.getPropertyValue("--bg");
const card = (name: string) => screen.findByRole<HTMLInputElement>("radio", { name });
const realMatchMedia = window.matchMedia;

afterEach(() => {
  window.matchMedia = realMatchMedia;
  document.documentElement.removeAttribute("style");
});

it("liệt kê Theo Windows, từng theme và lý do theme lỗi", async () => {
  const problems = [{ file: "C:\\themes\\hong.json", issues: [{ path: "tokens.ink", message: "Thiếu màu này." }] }];
  render(<ThemePicker ipc={ipcWith({ problems })} />);
  await waitFor(() => expect(screen.getAllByRole<HTMLInputElement>("radio").map((r) => r.labels![0].textContent)).toEqual(["Theo Windows", "Sáng", "Tối"]));
  expect(screen.getByText("1 theme lỗi")).toBeTruthy();
  expect(screen.getByText(/hong\.json.*tokens\.ink.*Thiếu màu này/)).toBeTruthy();
});

it("Theo Windows chọn theme tối khi Windows đang tối", async () => {
  window.matchMedia = ((query: string) => ({ matches: true, media: query, addEventListener() {}, removeEventListener() {} })) as unknown as typeof window.matchMedia;
  render(<ThemePicker ipc={ipcWith({})} />);
  await waitFor(() => expect(bg()).toBe("#000000"));
});

it("chọn theme thì đổi màu ngay và lưu lại", async () => {
  const ipc = ipcWith({});
  render(<ThemePicker ipc={ipc} />);
  await waitFor(() => expect(bg()).toBe("#ffffff"));
  fireEvent.click(await card("Tối"));
  await waitFor(() => expect(bg()).toBe("#000000"));
  expect(ipc.setTheme).toHaveBeenCalledWith("dark");
});

it("quay lại cửa sổ thì đọc lại file theme", async () => {
  const ipc = ipcWith({ selected: "light" });
  render(<ThemePicker ipc={ipc} />);
  await waitFor(() => expect(bg()).toBe("#ffffff"));
  ipc.state.themes = [theme("light", "Sáng", "light", "#fafafa"), dark];
  act(() => void window.dispatchEvent(new Event("focus")));
  await waitFor(() => expect(bg()).toBe("#fafafa"));
});

it("theme đang dùng bị lỗi thì giữ màu hiện tại", async () => {
  const ipc = ipcWith({ selected: "dark" });
  render(<ThemePicker ipc={ipc} />);
  await waitFor(() => expect(bg()).toBe("#000000"));
  ipc.state.themes = [light];
  ipc.state.problems = [{ file: "C:\\themes\\dark.json", issues: [{ path: "tokens.ink", message: "Thiếu màu này." }] }];
  act(() => void window.dispatchEvent(new Event("focus")));
  expect(await screen.findByText("1 theme lỗi")).toBeTruthy();
  expect((await card("dark (đang lỗi)")).checked).toBe(true);
  expect(bg()).toBe("#000000");
});

it("đọc lại mà theme không đổi thì không áp lại", async () => {
  const ipc = ipcWith({ selected: "light" });
  const read = vi.fn(ipc.themes);
  ipc.themes = read;
  const onTheme = vi.fn();
  render(<ThemePicker ipc={ipc} onTheme={onTheme} />);
  await waitFor(() => expect(onTheme).toHaveBeenCalledTimes(1));
  await act(async () => void window.dispatchEvent(new Event("focus")));
  expect(read).toHaveBeenCalledTimes(2);
  expect(onTheme).toHaveBeenCalledTimes(1);
});

it("tên theme có sẵn lấy từ bảng dịch, theme tự viết giữ nguyên tên", async () => {
  const files = Object.values(import.meta.glob("../../../themes/*.json", { import: "default", eager: true })) as Theme[];
  const themes = [...files.map((item) => ({ ...item, name: "?" })), theme("nau", "Nâu", "dark", "#000000")];
  render(<ThemePicker ipc={ipcWith({ themes })} />);
  expect(await screen.findByRole("radio", { name: "Biển" })).toBeTruthy();
  expect(screen.queryByRole("radio", { name: "?" })).toBeNull();
  expect(screen.getByRole("radio", { name: "Nâu" })).toBeTruthy();
});
