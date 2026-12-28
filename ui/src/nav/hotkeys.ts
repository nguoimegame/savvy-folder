/** Đổi phím tắt: phím người dùng đặt được dịch về phím mặc định, phím mặc định cũ thì bỏ. */

export const ACTIONS = [
  ["newTab", "Tab mới", "Ctrl+T"],
  ["closeTab", "Đóng tab", "Ctrl+W"],
  ["reopenTab", "Mở lại tab vừa đóng", "Ctrl+Shift+T"],
  ["newWindow", "Cửa sổ mới", "Ctrl+N"],
  ["newFolder", "Thư mục mới", "Ctrl+Shift+N"],
  ["palette", "Bảng lệnh", "Ctrl+Shift+P"],
  ["dual", "Hai khung cạnh nhau", "Ctrl+Shift+D"],
  ["search", "Tìm trong thư mục con", "Ctrl+K"],
  ["filter", "Lọc thư mục đang xem", "Ctrl+F"],
  ["reload", "Đọc lại", "F5"],
  ["address", "Gõ đường dẫn", "Ctrl+L"],
  ["rename", "Đổi tên", "F2"],
  ["copyPath", "Chép đường dẫn", "Ctrl+Shift+C"],
  ["fullscreen", "Toàn màn hình", "F11"],
  ["queuePaste", "Dán vào hàng đợi", "Ctrl+Shift+V"],
] as const;

export type Keys = Partial<Record<string, string>>;

interface Press {
  key: string;
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
}

const MODIFIERS = ["control", "shift", "alt", "meta", "altgraph"];

/** `Ctrl+Shift+T`; `null` khi phím không đặt làm phím tắt được (chữ trơn, Tab, phím bổ trợ). */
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

/** Phím đang bấm ứng với phím mặc định nào: chính nó, phím khác, hay `null` là đã bị bỏ. */
export function translate(e: Press, keys: Keys): Press | null {
  const pressed = combo(e);
  if (!pressed) return e;
  const moved = ACTIONS.filter(([id, , standard]) => keys[id] && keys[id] !== standard);
  const mine = moved.find(([id]) => keys[id] === pressed);
  if (mine) return parts(mine[2]);
  return moved.some(([, , standard]) => standard === pressed) ? null : e;
}
