import { expect, it } from "vitest";
import type { Tile } from "../ipc";
import { hit, neighbour, tokenOf } from "./tiles";

const tile = (id: number, x: number, y: number, w: number, h: number, over: Partial<Tile> = {}): Tile => ({
  id, kind: "file", x, y, w, h, depth: 1, name: `f${id}`, ext: "", size: 1, files: 1, unreadable: false, ...over,
});
// Folder 1 (children 2, 3) on the left, folder 4 (child 5) on the right, file 6 below both.
const map = [
  tile(1, 0, 0, 100, 100, { kind: "folder" }),
  tile(4, 100, 0, 100, 100, { kind: "folder" }),
  tile(6, 0, 100, 200, 40),
  tile(2, 2, 18, 48, 80, { depth: 2 }),
  tile(3, 50, 18, 48, 80, { depth: 2 }),
  tile(5, 102, 18, 96, 80, { depth: 2 }),
];
const at = (id: number) => map.find((t) => t.id === id)!;

it("hit trả ô sâu nhất, trên nhãn thì trả thư mục", () => {
  expect(hit(map, 60, 50)?.id).toBe(3);
  expect(hit(map, 60, 8)?.id).toBe(1);
  expect(hit(map, 300, 50)).toBeUndefined();
  expect(hit(map, -1, 50)).toBeUndefined();
  expect(hit([], 0, 0)).toBeUndefined();
});

it("neighbour sang ô kế bên cùng cấp và quay lại", () => {
  expect(neighbour(map, at(1), "ArrowRight")?.id).toBe(4);
  expect(neighbour(map, at(4), "ArrowLeft")?.id).toBe(1);
  expect(neighbour(map, at(1), "ArrowDown")?.id).toBe(6);
  expect(neighbour(map, at(2), "ArrowRight")?.id).toBe(3);
});

it("neighbour vượt ranh giới thư mục, không nhảy lên ô cha", () => {
  expect(neighbour(map, at(3), "ArrowRight")?.id).toBe(5);
  expect(neighbour(map, at(5), "ArrowLeft")?.id).toBe(3);
  expect(neighbour(map, at(5), "ArrowDown")?.id).toBe(6);
  expect(neighbour(map, at(5), "ArrowUp")?.id).toBe(5);
});

it("neighbour giữ nguyên khi hết ô, và chọn ô lớn nhất khi chưa chọn gì", () => {
  expect(neighbour(map, at(4), "ArrowRight")?.id).toBe(4);
  expect(neighbour(map, undefined, "ArrowUp")?.id).toBe(1);
  expect(neighbour([], undefined, "ArrowUp")).toBeUndefined();
});

it("bỏ qua ô không có chiều rộng hay chiều cao", () => {
  const flat = [tile(1, 0, 0, 100, 100), tile(1, 100, 0, 0, 100, { kind: "rest" }), tile(2, 100, 0, 50, 100)];
  expect(neighbour(flat, flat[0], "ArrowRight")).toBe(flat[2]);
  expect(hit([flat[1]], 100, 50)).toBeUndefined();
  expect(neighbour([flat[1]], undefined, "ArrowRight")).toBeUndefined();
});

it("tokenOf theo loại file", () => {
  const token = (ext: string) => tokenOf(tile(1, 0, 0, 1, 1, { ext }));
  expect(["jpg", "mp4", "mp3", "pdf", "ts", "xlsx", "zip", "exe", ""].map(token)).toEqual(
    ["img", "vid", "vid", "doc", "doc", "sheet", "app", "app", "app"],
  );
  expect(tokenOf(at(1))).toBe("folder");
});
