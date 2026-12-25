import { cleanup } from "@testing-library/react";
import { afterEach } from "vitest";

// jsdom không dàn trang: cho mọi phần tử một kích thước để danh sách ảo có chỗ vẽ.
Object.defineProperty(HTMLElement.prototype, "clientHeight", { configurable: true, get: () => 740 });
Object.defineProperty(HTMLElement.prototype, "clientWidth", { configurable: true, get: () => 1000 });
afterEach(cleanup);
