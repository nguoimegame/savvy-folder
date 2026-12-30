/// <reference types="vite/client" />
import { parseSync } from "vite";
import { expect, it } from "vitest";
import { translate, translateMessage } from ".";
import { en } from "./en";

/** Non-UI text: translation tables, test mocks, and the Vietnamese search query parser. */
const SKIP = [/^\.\//, /\.test\.tsx?$/, /fakeIpc\.ts$/, /test-setup\.ts$/, /search\/natural\.ts$/];
const VIETNAMESE = /[àáảãạăắằẳẵặâấầẩẫậđèéẻẽẹêếềểễệìíỉĩịòóỏõọôốồổỗộơớờởỡợùúủũụưứừửữựỳýỷỹỵ]/i;

/** Keys are paths relative to this folder: `../app/x.ts`; sibling files start with `./`. */
const sources = Object.entries(
  import.meta.glob("../**/*.{ts,tsx}", { query: "?raw", import: "default", eager: true }) as Record<string, string>,
).filter(([file]) => !SKIP.some((skip) => skip.test(file)));

type Node = { type: string; start: number; [key: string]: unknown };

/** Unmarked strings, and strings passed to `t()` or `msg()`. */
function scan([file, code]: [string, string]) {
  const loose: string[] = [];
  const keys: string[] = [];
  const at = (node: Node) => `${file.slice(3)}:${code.slice(0, node.start).split("\n").length}`;
  const walk = (node: unknown, marked: boolean) => {
    if (Array.isArray(node)) return node.forEach((n) => walk(n, marked));
    if (!node || typeof node !== "object") return;
    const n = node as Node;
    if (n.type === "CallExpression") {
      const callee = n.callee as Node & { name?: string };
      const args = n.arguments as Node[];
      if (callee.type === "Identifier" && ["t", "msg", "fileName"].includes(callee.name!)) {
        walk(args[0], true);
        return walk(args.slice(1), false);
      }
    }
    const value = n.type === "Literal" || n.type === "JSXText" ? n.value : n.type === "TemplateElement" ? (n.value as { raw: string }).raw : undefined;
    if (typeof value === "string") {
      if (marked && n.type === "Literal") keys.push(value);
      else if (VIETNAMESE.test(value)) loose.push(`${at(n)}  ${value.trim()}`);
      return;
    }
    // In `t(a ? "x" : "y")`, both branches are translatable strings; the condition is not.
    if (n.type === "ConditionalExpression") {
      walk(n.test, false);
      walk(n.consequent, marked);
      return walk(n.alternate, marked);
    }
    for (const [key, child] of Object.entries(n)) if (key !== "type") walk(child, marked);
  };
  walk(parseSync(file, code).program, false);
  return { loose, keys };
}

const scanned = sources.map(scan);

it("mọi chữ tiếng Việt của giao diện đều đi qua t(), msg() hoặc fileName()", () => {
  expect(scanned.flatMap((s) => s.loose)).toEqual([]);
});

it("mọi câu đã đánh dấu đều có bản tiếng Anh, giữ đủ chỗ điền", () => {
  const keys = [...new Set(scanned.flatMap((s) => s.keys))];
  expect(keys.filter((key) => !Object.hasOwn(en, key))).toEqual([]);
  const holes = (text: string) => (text.match(/\{\d+\}/g) ?? []).sort().join();
  expect(Object.entries(en).filter(([vi, english]) => holes(vi) !== holes(english) || VIETNAMESE.test(english))).toEqual([]);
});

it("điền chỗ trống và dịch câu của phần Rust", () => {
  expect(translate("vi", "Đã chép {0} mục", 3)).toBe("Đã chép 3 mục");
  expect(translateMessage("vi", "Đã xóa 2 mục")).toBe("Đã xóa 2 mục");
  expect(translateMessage("en", "Đã xóa 2 mục")).toBe("Deleted 2 items");
  expect(translateMessage("en", "Đã xóa 1 mục")).toBe("Deleted 1 item");
  expect(translateMessage("en", "Cập nhật sẽ đóng các trang Dropbox, MEGA đang mở. File đang tải lên sẽ bị dừng.")).toBe("Updating will close the open Dropbox, MEGA pages. Files still uploading will stop.");
  expect(translate("en", "{0} mục", 1)).toBe("1 item");
  expect(translate("en", "{0} mục", 21)).toBe("21 items");
});
