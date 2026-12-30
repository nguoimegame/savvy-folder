/** All Vietnamese accented letters, lowercase then uppercase. */
const marked = [..."aăâeêioôơuưy"].flatMap((base) => ["", "\u0300", "\u0301", "\u0309", "\u0303", "\u0323"].map((tone) => (base + tone).normalize("NFC")));
const small = [...marked.filter((letter) => !/[a-z]/.test(letter)), "đ"];
export const vietnamese = [...small, ...small.map((letter) => letter.toUpperCase())];

/**
 * Letters missing from font `family`. Missing letters render in the fallback font, so their width
 * changes with the fallback font; present letters keep the same width.
 */
export function missingLetters(context, family, letters = vietnamese) {
  const widths = (fallback) => {
    context.font = `100px "${family}", ${fallback}`;
    return letters.map((letter) => context.measureText(letter).width);
  };
  const [mono, serif] = [widths("Consolas, monospace"), widths('"Times New Roman", serif')];
  return letters.filter((_, i) => Math.abs(mono[i] - serif[i]) > 0.01);
}
