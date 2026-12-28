/** Hình nét của theme, vẽ trong khung 480 × 40: `line` là nét, `dash` là nét đứt, `fill` là mảng tô.
    Phần chính nằm bên phải, vì chỗ hẹp thì bên trái bị cắt. */
interface Art {
  line: string;
  dash?: string;
  fill?: string;
}

const many = (count: number, draw: (i: number) => string) => Array.from({ length: count }, (_, i) => draw(i)).join("");
const n = (value: number) => Math.round(value * 10) / 10;
const circle = (x: number, y: number, r: number) => `M${n(x - r)} ${n(y)}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0`;
const polygon = (x: number, y: number, r: number, sides: number) =>
  many(sides, (i) => `${i ? "L" : "M"}${n(x + r * Math.sin((i * 2 * Math.PI) / sides))} ${n(y - r * Math.cos((i * 2 * Math.PI) / sides))}`) + "Z";
/** Sao bốn cánh. */
const star = (x: number, y: number, r: number) => `M${x} ${y - r}Q${x} ${y} ${x + r} ${y}Q${x} ${y} ${x} ${y + r}Q${x} ${y} ${x - r} ${y}Q${x} ${y} ${x} ${y - r}Z`;
/** Năm cánh hoa quanh một nhụy. */
const flower = (x: number, y: number, r: number) =>
  many(5, (i) => circle(x + r * Math.sin((i * 2 * Math.PI) / 5), y - r * Math.cos((i * 2 * Math.PI) / 5), n(r * 0.62)));
const petal = (x: number, y: number) => `M${x} ${y}q7 -6 11 1q-6 5 -11 -1Z`;

const CURVES: Art = { line: many(13, (i) => `M${120 + i * 26} -6C${150 + i * 26} 14 ${200 + i * 26} 30 ${262 + i * 26} 46`) };

const HEXAGONS = Array.from({ length: 39 }, (_, i) => {
  const row = i % 3;
  return { x: 470 - Math.floor(i / 3) * 24 - (row % 2) * 12, y: 0 + row * 20.8, solid: [1, 6, 8, 13, 19, 27].includes(i), open: [15, 22, 26, 29, 30, 34, 37].includes(i) };
});

/** Theo mã của theme có sẵn. */
export const ARTS: Record<string, Art> = {
  // Đường cong
  light: CURVES,
  // Gợn nước
  dark: { line: many(10, (i) => circle(408, 40, 8 + i * 9)) + many(6, (i) => circle(210, -4, 6 + i * 8)) },
  // Máy bay giấy
  "savvy-paper": {
    line: "M404 19L448 5L431 35L422 24ZM448 5L422 24L421 34L426 29M246 25L270 14L262 33L256 28ZM270 14L256 28",
    dash: "M396 23C366 34 346 30 350 17C354 5 372 10 364 22C354 36 310 34 284 20M238 28C200 36 160 30 110 12",
    fill: "M448 5L422 24L421 34L426 29L431 35ZM270 14L256 28L262 33Z",
  },
  // Sóng và thuyền buồm
  "savvy-sea": {
    line: `M0 31${many(24, () => "q5 -6 10 0t10 0")}M10 38${many(24, () => "q5 -6 10 0t10 0")}M424 3V22M336 11q5 -6 8 0q3 -6 8 0M306 17q4 -5 6 0q2 -5 6 0`,
    fill: "M402 22H444L437 30H409ZM421 4V19H406ZM427 7V19H440Z",
  },
  // Cành đào
  "savvy-blossom": {
    line: `M484 8C446 2 424 22 384 19S312 30 262 20M404 19C396 10 388 8 378 7M330 24C322 32 312 34 304 34${[[440, 13, 7], [376, 9, 5], [350, 22, 7], [302, 32, 4.5], [266, 20, 6]].map(([x, y, r]) => circle(x, y, r * 0.3)).join("")}`,
    fill: [[440, 13, 7], [376, 9, 5], [350, 22, 7], [302, 32, 4.5], [266, 20, 6]].map(([x, y, r]) => flower(x, y, r)).join("") + petal(222, 12) + petal(188, 28) + petal(146, 16),
  },
  // Trăng và chòm sao
  "savvy-midnight": {
    line: "M382 10L350 26L318 14L286 29L246 18M318 14L304 4M212 30L180 12L146 24",
    fill:
      "M446 4A15 15 0 1 0 459 27A13 13 0 0 1 446 4Z" +
      [[382, 10, 6], [350, 26, 4], [318, 14, 7], [286, 29, 4], [246, 18, 6], [304, 4, 3], [212, 30, 4], [180, 12, 6], [146, 24, 4], [408, 30, 4], [472, 9, 4]].map(([x, y, r]) => star(x, y, r)).join(""),
  },
  // Mạng tinh thể than
  "savvy-charcoal": {
    line: HEXAGONS.filter((h) => !h.open).map((h) => polygon(h.x, h.y, 13.9, 6)).join(""),
    fill: HEXAGONS.filter((h) => h.solid).map((h) => polygon(h.x, h.y, 10, 6)).join(""),
  },
  // Làn khói
  "savvy-violet": {
    line:
      many(7, (i) => `M${90 + i * 12} 44C${170 + i * 8} ${-22 + i * 5} ${230 + i * 6} ${58 - i * 3} ${310 + i * 3} ${20 + i * 2}S${400 + i * 3} ${-14 + i * 5} ${436 - i * 2} ${8 + i * 2.5}`) +
      "M436 8C456 14 456 34 440 34S426 18 437 18S447 27 440 28",
  },
};

/** Theme người dùng tự viết không có hình riêng, nên dùng đường cong. */
export function ThemeArt({ id, className, color }: { id: string; className: string; color?: string }) {
  const art = Object.hasOwn(ARTS, id) ? ARTS[id] : CURVES;
  return (
    <svg className={className} style={{ color }} viewBox="0 0 480 40" preserveAspectRatio="xMaxYMid slice" aria-hidden="true">
      {art.fill && <path d={art.fill} fill="currentColor" stroke="none" opacity="0.45" />}
      <path d={art.line} />
      {art.dash && <path d={art.dash} strokeDasharray="4 5" />}
    </svg>
  );
}

/** Nằm ở dải tab, sau các tab và bên trái nút của cửa sổ. */
export function Backdrop({ id }: { id?: string }) {
  return id === undefined ? null : <ThemeArt id={id} className="backdrop" />;
}
