/** Hai chùm đường cong ở góc dưới trái và trên phải, nằm sau các khung kính. */
const LINES = Array.from({ length: 13 }, (_, i) => {
  const k = i * 26;
  const n = Math.round;
  return (
    `M-60 ${520 + k}C${90 + k} ${n(470 + k * 0.6)} ${150 + k} ${n(690 + k * 0.3)} ${n(330 + k * 1.4)} 830` +
    `M${880 - k}-20C${n(930 - k * 0.7)} ${n(70 + k * 0.5)} ${n(1080 - k * 0.3)} ${40 + k} 1230 ${130 + k}`
  );
}).join("");

export function Backdrop() {
  return (
    <svg className="backdrop" viewBox="0 0 1200 800" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
      <path d={LINES} />
    </svg>
  );
}
