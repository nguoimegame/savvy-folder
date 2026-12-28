/** Các địa chỉ đã gõ, mới nhất đứng đầu, nhớ qua lần mở sau. */
const KEY = "sfe.addresses";
const KEPT = 20;

export function typed(): string[] {
  try {
    const list: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(list) ? list.filter((t) => typeof t === "string") : [];
  } catch {
    return [];
  }
}

export function remember(text: string) {
  const rest = typed().filter((t) => t.toLowerCase() !== text.toLowerCase());
  localStorage.setItem(KEY, JSON.stringify([text, ...rest].slice(0, KEPT)));
}
