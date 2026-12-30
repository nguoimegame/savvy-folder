import { t } from "../i18n";

/** Shortcut remapping: user-bound keys map to the default key, and the old default is ignored. */

export const ACTIONS = [
  ["newTab", t("Tab mới"), "Ctrl+T"],
  ["closeTab", t("Đóng tab"), "Ctrl+W"],
  ["reopenTab", t("Mở lại tab vừa đóng"), "Ctrl+Shift+T"],
  ["newWindow", t("Cửa sổ mới"), "Ctrl+N"],
  ["newFolder", t("Thư mục mới"), "Ctrl+Shift+N"],
  ["palette", t("Bảng lệnh"), "Ctrl+Shift+P"],
  ["dual", t("Hai khung cạnh nhau"), "Ctrl+Shift+D"],
  ["search", t("Tìm trong thư mục con"), "Ctrl+K"],
  ["filter", t("Lọc thư mục đang xem"), "Ctrl+F"],
  ["reload", t("Đọc lại"), "F5"],
  ["address", t("Gõ đường dẫn"), "Ctrl+L"],
  ["rename", t("Đổi tên"), "F2"],
  ["copyPath", t("Chép đường dẫn"), "Ctrl+Shift+C"],
  ["fullscreen", t("Toàn màn hình"), "F11"],
  ["queuePaste", t("Dán vào hàng đợi"), "Ctrl+Shift+V"],
] as const;

export type Keys = Partial<Record<string, string>>;

interface Press {
  key: string;
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
}

const MODIFIERS = ["control", "shift", "alt", "meta", "altgraph"];

/** `Ctrl+Shift+T`; `null` if the key cannot be bound (plain letters, Tab, modifier keys). */
export function combo(e: Press): string | null {
  const key = e.key.toLowerCase();
  if (MODIFIERS.includes(key) || key === "tab" || key === "escape") return null;
  if (!e.ctrlKey && !e.altKey && !/^f\d{1,2}$/.test(key)) return null;
  const name = e.key.length === 1 || /^f\d/.test(key) ? e.key.toUpperCase() : e.key;
  return [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", name].filter(Boolean).join("+");
}

const parts = (text: string): Press => {
  const names = text.split("+");
  const key = names[names.length - 1];
  return { key: key.length === 1 ? key.toLowerCase() : key, ctrlKey: names.includes("Ctrl"), shiftKey: names.includes("Shift"), altKey: names.includes("Alt") };
};

/** Default key corresponding to the pressed key: itself, another key, or `null` if disabled. */
export function translate(e: Press, keys: Keys): Press | null {
  const pressed = combo(e);
  if (!pressed) return e;
  const moved = ACTIONS.filter(([id, , standard]) => keys[id] && keys[id] !== standard);
  const mine = moved.find(([id]) => keys[id] === pressed);
  if (mine) return parts(mine[2]);
  return moved.some(([, , standard]) => standard === pressed) ? null : e;
}
