/** Theme line art drawn in a 480 × 40 frame: `line` is stroke, `dash` is dashed stroke, `fill` is
    filled shape. The focal part is on the right because the left side clips when narrow. */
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
/** Four-pointed star. */
const star = (x: number, y: number, r: number) => `M${x} ${y - r}Q${x} ${y} ${x + r} ${y}Q${x} ${y} ${x} ${y + r}Q${x} ${y} ${x - r} ${y}Q${x} ${y} ${x} ${y - r}Z`;
/** Five petals around a center. */
const flower = (x: number, y: number, r: number) =>
  many(5, (i) => circle(x + r * Math.sin((i * 2 * Math.PI) / 5), y - r * Math.cos((i * 2 * Math.PI) / 5), n(r * 0.62)));
const petal = (x: number, y: number) => `M${x} ${y}q7 -6 11 1q-6 5 -11 -1Z`;

/** Polyline around (x, y), scaled by `size` and rotated `turn` degrees. */
const shape = (points: number[][], x: number, y: number, size: number, turn = 0) => {
  const [sin, cos] = [Math.sin((turn * Math.PI) / 180) * size, Math.cos((turn * Math.PI) / 180) * size];
  return points.map(([px, py], i) => `${i ? "L" : "M"}${n(x + px * cos - py * sin)} ${n(y + px * sin + py * cos)}`).join("");
};
/** Double-pointed leaf growing from (x, y) at `turn` degrees (0 points right). */
const leaf = (x: number, y: number, length: number, turn: number) => {
  const at = (along: number, side: number) => {
    const a = (turn * Math.PI) / 180;
    return `${n(x + length * (along * Math.cos(a) - side * Math.sin(a)))} ${n(y + length * (along * Math.sin(a) + side * Math.cos(a)))}`;
  };
  return `M${x} ${y}Q${at(0.45, 0.42)} ${at(1, 0)}Q${at(0.45, -0.42)} ${x} ${y}Z`;
};
const swallow = (x: number, y: number) => `M${x} ${y}q5 -3 8 -1q4 -9 14 -10q-7 5 -8 11l12 5l-9 -1l5 5l-11 -6q-3 6 -10 8q4 -5 4 -10q-3 0 -5 -1Z`;
/** Right half of a maple leaf, from tip to stem; the left half is mirrored. */
const HALF_MAPLE = [[0, -10], [2, -6], [4.5, -7.5], [4, -2.5], [9.5, -4.5], [7.5, -1], [10, 1], [4.5, 4.5], [5, 6.5], [0.5, 5.5]];
const MAPLE = [...HALF_MAPLE, ...HALF_MAPLE.slice(1).reverse().map(([x, y]) => [-x, y])];
/** Six snowflake arms, each with two barbs. */
const snowflake = (x: number, y: number, r: number) =>
  many(6, (i) => shape([[0, 0], [0, -1]], x, y, r, i * 60) + shape([[-0.3, -0.85], [0, -0.55], [0.3, -0.85]], x, y, r, i * 60));
const PINE = [[0, -10], [3.5, -5], [2, -5], [5.5, 0], [3, 0], [7, 6], [-7, 6], [-3, 0], [-5.5, 0], [-2, -5], [-3.5, -5]];

const WILLOWS = [[448, 34], [424, 25], [398, 33], [372, 18]];
const MAPLES = [[420, 15, 1.15, 20], [372, 26, 0.85, -35], [328, 11, 0.7, 60], [270, 27, 0.8, 15], [206, 12, 0.6, -50]];
const SNOW = [[428, 14, 10], [376, 13, 7], [326, 20, 9], [270, 11, 6], [214, 25, 7]];

const CURVES: Art = { line: many(13, (i) => `M${120 + i * 26} -6C${150 + i * 26} 14 ${200 + i * 26} 30 ${262 + i * 26} 46`) };

const HEXAGONS = Array.from({ length: 39 }, (_, i) => {
  const row = i % 3;
  return { x: 470 - Math.floor(i / 3) * 24 - (row % 2) * 12, y: 0 + row * 20.8, solid: [1, 6, 8, 13, 19, 27].includes(i), open: [15, 22, 26, 29, 30, 34, 37].includes(i) };
});

/** Keyed by built-in theme ID. */
export const ARTS: Record<string, Art> = {
  // Curves
  light: CURVES,
  // Ripples
  dark: { line: many(10, (i) => circle(408, 40, 8 + i * 9)) + many(6, (i) => circle(210, -4, 6 + i * 8)) },
  // Paper airplane
  "savvy-paper": {
    line: "M404 19L448 5L431 35L422 24ZM448 5L422 24L421 34L426 29M246 25L270 14L262 33L256 28ZM270 14L256 28",
    dash: "M396 23C366 34 346 30 350 17C354 5 372 10 364 22C354 36 310 34 284 20M238 28C200 36 160 30 110 12",
    fill: "M448 5L422 24L421 34L426 29L431 35ZM270 14L256 28L262 33Z",
  },
  // Waves and sailboat
  "savvy-sea": {
    line: `M0 31${many(24, () => "q5 -6 10 0t10 0")}M10 38${many(24, () => "q5 -6 10 0t10 0")}M424 3V22M336 11q5 -6 8 0q3 -6 8 0M306 17q4 -5 6 0q2 -5 6 0`,
    fill: "M402 22H444L437 30H409ZM421 4V19H406ZM427 7V19H440Z",
  },
  // Peach blossom branch
  "savvy-blossom": {
    line: `M484 8C446 2 424 22 384 19S312 30 262 20M404 19C396 10 388 8 378 7M330 24C322 32 312 34 304 34${[[440, 13, 7], [376, 9, 5], [350, 22, 7], [302, 32, 4.5], [266, 20, 6]].map(([x, y, r]) => circle(x, y, r * 0.3)).join("")}`,
    fill: [[440, 13, 7], [376, 9, 5], [350, 22, 7], [302, 32, 4.5], [266, 20, 6]].map(([x, y, r]) => flower(x, y, r)).join("") + petal(222, 12) + petal(188, 28) + petal(146, 16),
  },
  // Moon and constellations
  "savvy-midnight": {
    line: "M382 10L350 26L318 14L286 29L246 18M318 14L304 4M212 30L180 12L146 24",
    fill:
      "M446 4A15 15 0 1 0 459 27A13 13 0 0 1 446 4Z" +
      [[382, 10, 6], [350, 26, 4], [318, 14, 7], [286, 29, 4], [246, 18, 6], [304, 4, 3], [212, 30, 4], [180, 12, 6], [146, 24, 4], [408, 30, 4], [472, 9, 4]].map(([x, y, r]) => star(x, y, r)).join(""),
  },
  // Charcoal crystal lattice
  "savvy-charcoal": {
    line: HEXAGONS.filter((h) => !h.open).map((h) => polygon(h.x, h.y, 13.9, 6)).join(""),
    fill: HEXAGONS.filter((h) => h.solid).map((h) => polygon(h.x, h.y, 10, 6)).join(""),
  },
  // Wisps of smoke
  "savvy-violet": {
    line:
      many(7, (i) => `M${90 + i * 12} 44C${170 + i * 8} ${-22 + i * 5} ${230 + i * 6} ${58 - i * 3} ${310 + i * 3} ${20 + i * 2}S${400 + i * 3} ${-14 + i * 5} ${436 - i * 2} ${8 + i * 2.5}`) +
      "M436 8C456 14 456 34 440 34S426 18 437 18S447 27 440 28",
  },
  // Young willow branch and swallows
  "savvy-spring": {
    line: WILLOWS.map(([x, end]) => `M${x} -2Q${x + 3} ${n(end / 2)} ${x - 2} ${end}`).join(""),
    fill:
      WILLOWS.map(([x, end]) => many(Math.floor(end / 7), (i) => leaf(x + 1, 2 + i * 7, 10, 50) + leaf(x + 1, 5 + i * 7, 10, 130)) + leaf(x - 2, end - 1, 8, 95)).join("") +
      swallow(316, 20) + swallow(262, 14) + swallow(206, 27),
  },
  // Sun, clouds, and kite
  "savvy-summer": {
    line:
      many(12, (i) => shape([[0, -12.5], [0, i % 2 ? -15 : -17.5]], 412, 19, 1, i * 30)) + circle(412, 19, 9) +
      "M340 33H376a5 5 0 0 0 0 -10a9 9 0 0 0 -17 -3a7 7 0 0 0 -11 4a4.5 4.5 0 0 0 -8 9ZM214 17H238a4 4 0 0 0 0 -8a7 7 0 0 0 -13 -1a5 5 0 0 0 -11 9Z" +
      "M306 4L318 13L300 29L294 11ZM306 4L300 29M294 11L318 13",
    dash: "M300 29C292 42 276 24 262 32S236 38 222 30",
    fill: circle(412, 19, 9) + "M306 4L318 13L300 29Z",
  },
  // Falling maple leaves in the wind
  "savvy-autumn": {
    line:
      MAPLES.map(([x, y, size, turn]) => shape([[0, 10.5], [0, -5]], x, y, size, turn) + shape([[-5, -1.5], [0, 3], [5, -1.5]], x, y, size, turn)).join("") +
      "M140 22C190 38 226 34 246 22S300 8 312 26M336 34C362 44 384 38 398 30S436 26 452 34",
    fill: MAPLES.map(([x, y, size, turn]) => shape(MAPLE, x, y, size, turn) + "Z").join(""),
  },
  // Snowflakes and pine forest
  "savvy-winter": {
    line: SNOW.map(([x, y, r]) => snowflake(x, y, r)).join(""),
    fill:
      [[458, 30, 1.7], [402, 34, 1.1], [390, 37, 0.8], [352, 35, 1], [340, 38, 0.7], [298, 36, 0.9], [244, 37, 0.8]].map(([x, y, size]) => shape(PINE, x, y, size) + "Z").join("") +
      [[402, 8], [350, 7], [300, 9], [242, 20], [188, 10], [404, 20], [160, 28]].map(([x, y]) => circle(x, y, 1.3)).join(""),
  },
};

/** User-authored themes have no custom artwork, so fall back to curves. */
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

/** Fills the empty space in the tab strip between the + button and window controls; shrinks away
    as tabs fill the bar. */
export function Backdrop({ id }: { id?: string }) {
  return id === undefined ? null : <ThemeArt id={id} className="backdrop" />;
}
