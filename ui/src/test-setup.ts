import { cleanup } from "@testing-library/react";
import { afterEach } from "vitest";

// Test viết theo giao diện tiếng Việt; jsdom thì báo `en-US`.
Object.defineProperty(navigator, "languages", { configurable: true, get: () => ["vi-VN"] });

// jsdom không dàn trang: cho mọi phần tử một kích thước để danh sách ảo có chỗ vẽ.
Object.defineProperty(HTMLElement.prototype, "clientHeight", { configurable: true, get: () => 740 });
Object.defineProperty(HTMLElement.prototype, "clientWidth", { configurable: true, get: () => 1000 });
afterEach(cleanup);

// jsdom không có ResizeObserver; kích thước ở trên không đổi nên không cần báo gì.
window.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};

// jsdom không có matchMedia; test muốn giả Windows ở chế độ tối thì gán đè.
window.matchMedia ??= (query: string) =>
  ({ matches: false, media: query, addEventListener() {}, removeEventListener() {} }) as unknown as MediaQueryList;
