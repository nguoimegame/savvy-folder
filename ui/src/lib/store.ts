/** Bộ nhớ của giao diện qua lần mở sau. Chỉ là tiện nghi: hỏng hay bị chặn thì app vẫn chạy. */

/** `undefined` khi chưa lưu, hoặc chuỗi đã hỏng. Nơi gọi tự kiểm tra hình dạng của dữ liệu. */
export function readStored(key: string): unknown {
  try {
    return JSON.parse(localStorage.getItem(key) ?? "null") ?? undefined;
  } catch {
    return undefined;
  }
}

export function writeStored(key: string, value: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // đầy hoặc bị chặn: lần mở sau về mặc định
  }
}

/** Các chuỗi trong một danh sách đọc từ bộ nhớ. */
export const texts = (list: unknown): string[] => (Array.isArray(list) ? list.filter((t): t is string => typeof t === "string") : []);
