import { cleanup } from "@testing-library/react";
import { afterEach } from "vitest";

// Tests are written against the Vietnamese UI; jsdom reports `en-US`.
Object.defineProperty(navigator, "languages", { configurable: true, get: () => ["vi-VN"] });

// jsdom does no layout: give every element a size so virtualized lists have space to render.
Object.defineProperty(HTMLElement.prototype, "clientHeight", { configurable: true, get: () => 740 });
Object.defineProperty(HTMLElement.prototype, "clientWidth", { configurable: true, get: () => 1000 });
afterEach(cleanup);

// jsdom has no ResizeObserver; the size above never changes, so nothing needs to be reported.
window.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};

// jsdom has no matchMedia; tests simulating Windows dark mode override this.
window.matchMedia ??= (query: string) =>
  ({ matches: false, media: query, addEventListener() {}, removeEventListener() {} }) as unknown as MediaQueryList;
