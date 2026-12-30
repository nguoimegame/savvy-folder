import type { ReactNode } from "react";

const ground = <ellipse cx="110" cy="137" rx="78" ry="6" className="art-shadow" />;
const plus = (x: number, y: number, r: number) => <path d={`M${x} ${y - r}v${2 * r}M${x - r} ${y}h${2 * r}`} className="art-acc" />;

const ARTS = {
  /** Open folder, sheet of paper with a few lines of text. */
  empty: (
    <>
      {ground}
      <path d="M46 44c0-5 4-9 9-9h34l12 13h64c5 0 9 4 9 9v64H46z" className="art-back" />
      <path d="M72 28h62l14 14v60H72z" className="art-paper" />
      <path d="M84 52h44M84 64h52" className="art-acc art-soft" />
      <path d="M36 78c-1-5 3-9 8-9h132c5 0 9 4 8 9l-9 44c-1 5-5 8-9 8H54c-5 0-8-3-9-8z" className="art-front" />
      {plus(182, 30, 6)}
      {plus(30, 52, 4)}
    </>
  ),
  /** Magnifying glass over a sheet of paper. */
  nomatch: (
    <>
      {ground}
      <path d="M56 24h62l18 18v88H56z" className="art-paper" />
      <path d="M118 24v18h18" className="art-line" />
      <path d="M70 58h36M70 74h24M70 90h30" className="art-line" />
      <path d="M150 112l22 20" className="art-handle" />
      <circle cx="132" cy="92" r="27" className="art-lens" />
      <path d="M122 82l20 20M142 82l-20 20" className="art-acc" />
      {plus(182, 40, 5)}
    </>
  ),
  /** Folder split in two. */
  error: (
    <>
      {ground}
      <path d="M40 44c0-5 4-9 9-9h32l12 13h8l-9 22 13 18-11 20 6 22H49c-5 0-9-4-9-9z" className="art-front" />
      <path d="M115 48h56c5 0 9 4 9 9v64c0 5-4 9-9 9h-57l-6-22 11-20-13-18z" className="art-back" />
      <path d="M108 14v12M88 20l6 9M128 20l-6 9" className="art-warn" />
    </>
  ),
  /** Cursor selecting a card. */
  pick: (
    <>
      {ground}
      <rect x="50" y="22" width="84" height="100" rx="12" className="art-paper" transform="rotate(-8 92 72)" />
      <rect x="66" y="24" width="88" height="102" rx="12" className="art-paper" />
      <path d="M82 84l18-20 14 14 9-9 15 15" className="art-acc art-soft" />
      <path d="M82 102h40" className="art-line" />
      <path d="M132 86l34 14-14 6-6 15z" className="art-cursor" />
    </>
  ),
} satisfies Record<string, ReactNode>;

/** Illustration for empty states. Adjacent text says enough, so screen readers ignore it. */
export function Art({ name }: { name: keyof typeof ARTS }) {
  return (
    <svg className={`art art-${name}`} viewBox="0 0 220 150" aria-hidden="true">
      {ARTS[name]}
    </svg>
  );
}
