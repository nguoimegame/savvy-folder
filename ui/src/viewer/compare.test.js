import { expect, it } from "vitest";
import { LONG_LINE, changeStarts, clip, firstDifference, isBinary, matches, nearChanges, pairLines, pairWords, splitLines, splitsAt } from "../../../extensions/savvy-compare/diff.js";
import { buildTree, canOpen, flatten, toCopy } from "../../../extensions/savvy-compare/tree.js";

const show = (left, right, options) => {
  const [a, b] = [splitLines(left), splitLines(right)];
  return pairLines(a, b, options).map((r) => `${r.left < 0 ? "-" : a[r.left]}${r.changed ? "≠" : "="}${r.right < 0 ? "-" : b[r.right]}`);
};

it("ghép dòng thêm, xóa, sửa", () => {
  expect(show("a\nb\nc", "a\nb\nc")).toEqual(["a=a", "b=b", "c=c"]);
  expect(show("a\nb\nc", "a\nx\nc\nd")).toEqual(["a=a", "b≠x", "c=c", "-≠d"]);
  expect(show("a\nb\nc\nd", "a\nd")).toEqual(["a=a", "b≠-", "c≠-", "d=d"]);
  expect(show("", "a")).toEqual(["≠a"]);
  expect(show("a\r\nb", "a\nb")).toEqual(["a=a", "b=b"]);
});

it("bỏ qua khoảng trắng khi được yêu cầu", () => {
  expect(show("  a  b", "a b")).toEqual(["  a  b≠a b"]);
  expect(show("  a  b", "a b", { ignoreSpace: true })).toEqual(["  a  b=a b"]);
});

it("chuỗi khớp luôn đúng và dài nhất trên dữ liệu ngẫu nhiên", () => {
  let seed = 7;
  const random = (n) => (seed = (seed * 1103515245 + 12345) % 2147483648) % n;
  const longest = (a, b) => {
    const row = new Array(b.length + 1).fill(0);
    for (const x of a) for (let j = 1, corner = 0; j <= b.length; j++) [corner, row[j]] = [row[j], x === b[j - 1] ? corner + 1 : Math.max(row[j], row[j - 1])];
    return row[b.length];
  };
  for (let round = 0; round < 400; round++) {
    const [a, b] = [0, 1].map(() => Array.from({ length: random(14) }, () => random(4)));
    const found = matches(a, b);
    found.forEach(([i, j], n) => {
      expect(a[i]).toBe(b[j]);
      if (n) expect(i > found[n - 1][0] && j > found[n - 1][1]).toBe(true);
    });
    // Anchors on lines that occur once may give up a little length for a more readable result.
    const once = a.some((x) => a.filter((y) => y === x).length === 1 && b.filter((y) => y === x).length === 1);
    if (!once) expect(found.length).toBe(longest(a, b));
  }
});

it("file dài khác hẳn nhau vẫn xong nhanh", () => {
  const many = (tag) => Array.from({ length: 60_000 }, (_, i) => (i % 3 ? `${tag}${i}` : "}"));
  const began = performance.now();
  expect(pairLines(many("a"), many("b")).length).toBeGreaterThanOrEqual(60_000);
  expect(performance.now() - began).toBeLessThan(4000);
});

it("tìm đầu mỗi chỗ khác và giữ vài dòng quanh đó", () => {
  const rows = pairLines([..."abcdefghij"], [..."abXdefghiY"]);
  expect(changeStarts(rows)).toEqual([2, 9]);
  expect(nearChanges(rows, 1).map((r) => r.left)).toEqual([1, 2, 3, 8, 9]);
});

it("đánh dấu đúng chữ khác trong dòng", () => {
  const [left, right] = pairWords("giá là 10 đồng", "giá là 20 đồng");
  expect(left.filter((p) => p.changed).map((p) => p.text)).toEqual(["10"]);
  expect(right.map((p) => p.text).join("")).toBe("giá là 20 đồng");
});

it("dòng rất dài: chỉ vẽ một đoạn, bắt đầu gần chỗ khác", () => {
  const [a, b] = ["1", "2"].map((x) => "a".repeat(50_000) + x + "b".repeat(50_000));
  const pieces = pairWords(a, b)[1];
  expect(pieces.map((p) => p.changed)).toEqual([false, true, false]);
  const drawn = clip(pieces, splitsAt(a, b));
  expect(drawn.find((p) => p.changed).text).toBe("2");
  expect(drawn.reduce((n, p) => n + p.text.length, 0)).toBe(LONG_LINE + 2);
  expect(drawn[0].text + drawn.at(-1).text).toBe("……");
  expect(clip([{ text: "ngắn" }])).toEqual([{ text: "ngắn" }]);
});

it("nhận file nhị phân và chỗ khác đầu tiên", () => {
  expect(isBinary(new Uint8Array([1, 0, 2]))).toBe(true);
  expect(isBinary(new Uint8Array([0xff, 0xfe, 97, 0]))).toBe(false);
  expect(firstDifference(new Uint8Array([1, 2]), new Uint8Array([1, 3]))).toBe(1);
  expect(firstDifference(new Uint8Array([1, 2]), new Uint8Array([1, 2, 3]))).toBe(2);
  expect(firstDifference(new Uint8Array([1]), new Uint8Array([1]))).toBe(-1);
});

const entry = (rel, status, isFolder = false) => ({ rel, status, isFolder, leftSize: isFolder || status === "onlyRight" ? null : 1, rightSize: isFolder || status === "onlyLeft" ? null : 1 });
const tree = () =>
  buildTree([entry("b.txt", "same"), entry("Con", "same", true), entry("con\\a10.txt", "newerLeft"), entry("Con\\a2.txt", "same"), entry("moi", "onlyRight", true), entry("a.txt", "onlyLeft"), entry("rong", "same", true)]);

it("dựng cây: thư mục trước, tên theo số, gộp khác hoa thường, thư mục có gì khác bên trong thì tính là khác", () => {
  const all = flatten(tree(), { closed: new Set(), onlyDifferences: false });
  expect(all.map((n) => `${n.depth} ${n.name}`)).toEqual(["0 Con", "1 a2.txt", "1 a10.txt", "0 moi", "0 rong", "0 a.txt", "0 b.txt"]);
  expect(all.filter((n) => n.differs).map((n) => n.name)).toEqual(["Con", "a10.txt", "moi", "a.txt"]);
  expect(flatten(tree(), { closed: new Set(["Con"]), onlyDifferences: true }).map((n) => n.name)).toEqual(["Con", "moi", "a.txt"]);
});

it("chép: chỉ mục khác nhau có ở bên nguồn, chọn thư mục là chọn bên trong", () => {
  const all = flatten(tree(), { closed: new Set(), onlyDifferences: false });
  expect(toCopy(all, "right").sort()).toEqual(["a.txt", "con\\a10.txt"]);
  expect(toCopy(all, "left").sort()).toEqual(["con\\a10.txt", "moi"]);
  expect(toCopy([all[0]], "right")).toEqual(["con\\a10.txt"]);
  expect([entry("x", "different"), entry("x", "onlyLeft"), entry("x", "same", true)].map(canOpen)).toEqual([true, false, false]);
});
