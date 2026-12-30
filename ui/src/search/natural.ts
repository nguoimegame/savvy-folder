/** A search syntax fragment parsed from a natural query, with its Vietnamese explanation. */
interface Part {
  term: string;
  label: string;
}

interface Token {
  /** Original text typed by the user after stripping surrounding punctuation. */
  raw: string;
  /** NFC-normalized lowercase, preserving Vietnamese diacritics. */
  lower: string;
  /** Accent-stripped lowercase, matching `text::fold` in the Rust core. */
  folded: string;
  /** ASCII-only characters (English or Vietnamese typed without accents). */
  ascii: boolean;
}

interface Match {
  at: number;
  part: Part;
  /** Extension set when `part.term` is `ext:`, used to drop broader types when narrower ones exist. */
  exts?: Set<string>;
}

interface Amount {
  termNum: string;
  labelNum: string;
  unit: string;
  len: number;
}

type SizeOp = ">" | ">=" | "<" | "<=";
type AgeUnit = "day" | "week" | "month" | "year";

const fold = (s: string): string =>
  s
    .normalize("NFD")
    .replace(/\p{M}+/gu, "")
    .replace(/[đĐ]/g, "d")
    .toLowerCase();

const isAscii = (s: string): boolean => /^[\x00-\x7f]+$/.test(s);

/** Split by whitespace and strip surrounding punctuation, keeping `< > =` for size parsing. */
function tokenize(sentence: string): Token[] {
  const out: Token[] = [];
  for (const piece of sentence.trim().split(/\s+/)) {
    const raw = piece.replace(/^[()[\]{},;.?"'“”‘’]+|[()[\]{},;.?"'“”‘’]+$/g, "");
    if (!raw) continue;
    const lower = raw.normalize("NFC").toLocaleLowerCase("vi");
    out.push({ raw, lower, folded: fold(lower), ascii: isAscii(lower) });
  }
  return out;
}

/**
 * Match a word against a canonical pattern: exact with accents, or accent-folded when typed
 * without accents (ASCII-only). This keeps “thẻ” from matching “the” and “Mỹ” from matching “my”.
 */
function wordIs(token: Token, target: string): boolean {
  return token.lower === target || (token.ascii && token.folded === fold(target));
}

function matchPhrase(tokens: Token[], used: boolean[], at: number, words: readonly string[]): boolean {
  if (at + words.length > tokens.length) return false;
  for (let i = 0; i < words.length; i++) {
    if (used[at + i] || !wordIs(tokens[at + i], words[i])) return false;
  }
  return true;
}

function claim(used: boolean[], from: number, count: number): void {
  for (let i = from; i < from + count; i++) used[i] = true;
}

const SIZE_UNITS: Record<string, string> = {
  b: "b",
  byte: "b",
  bytes: "b",
  kb: "kb",
  mb: "mb",
  gb: "gb",
  tb: "tb",
};

function readAmount(tokens: Token[], used: boolean[], at: number): Amount | null {
  if (at >= tokens.length || used[at]) return null;
  const attached = tokens[at].lower.match(/^(\d+(?:[.,]\d+)?)(bytes?|kb|mb|gb|tb|b)$/);
  if (attached) {
    return {
      termNum: attached[1].replace(",", "."),
      labelNum: attached[1].replace(".", ","),
      unit: SIZE_UNITS[attached[2]],
      len: 1,
    };
  }
  if (/^\d+(?:[.,]\d+)?$/.test(tokens[at].raw) && at + 1 < tokens.length && !used[at + 1]) {
    const next = tokens[at + 1];
    const unit = next.ascii ? SIZE_UNITS[next.folded] : undefined;
    if (unit) {
      return {
        termNum: tokens[at].raw.replace(",", "."),
        labelNum: tokens[at].raw.replace(".", ","),
        unit,
        len: 2,
      };
    }
  }
  return null;
}

function sizeLabel(op: SizeOp, amount: Amount): string {
  const shown = `${amount.labelNum} ${amount.unit.toUpperCase()}`;
  if (op === ">") return `lớn hơn ${shown}`;
  if (op === ">=") return `từ ${shown} trở lên`;
  if (op === "<") return `nhỏ hơn ${shown}`;
  return `tối đa ${shown}`;
}

/** Size comparison phrases, ordered longest-first to match full phrases. */
const SIZE_PREFIXES: readonly [readonly string[], SizeOp][] = [
  [["bigger", "than"], ">"],
  [["larger", "than"], ">"],
  [["greater", "than"], ">"],
  [["more", "than"], ">"],
  [["heavier", "than"], ">"],
  [["smaller", "than"], "<"],
  [["less", "than"], "<"],
  [["lighter", "than"], "<"],
  [["at", "least"], ">="],
  [["at", "most"], "<="],
  [["lớn", "hơn"], ">"],
  [["nhiều", "hơn"], ">"],
  [["nặng", "hơn"], ">"],
  [["vượt", "quá"], ">"],
  [["nhỏ", "hơn"], "<"],
  [["ít", "hơn"], "<"],
  [["nhẹ", "hơn"], "<"],
  [["bé", "hơn"], "<"],
  [["tối", "đa"], "<="],
  [["không", "quá"], "<="],
  [["over"], ">"],
  [["above"], ">"],
  [["under"], "<"],
  [["below"], "<"],
  [["trên"], ">"],
  [["hơn"], ">"],
  [["vượt"], ">"],
  [["dưới"], "<"],
];

const SIZE_RANGES: readonly [readonly string[], readonly string[]][] = [
  [["từ"], ["đến"]],
  [["từ"], ["tới"]],
  [["between"], ["and"]],
  [["from"], ["to"]],
];

function extractSizes(tokens: Token[], used: boolean[], matches: Match[]): void {
  for (let i = 0; i < tokens.length; i++) {
    if (used[i]) continue;

    // Size range: "từ 10mb đến 50mb", "between 10mb and 50mb".
    let matched = false;
    for (const [start, mid] of SIZE_RANGES) {
      if (!matchPhrase(tokens, used, i, start)) continue;
      const a1 = readAmount(tokens, used, i + start.length);
      if (!a1) continue;
      const midAt = i + start.length + a1.len;
      if (!matchPhrase(tokens, used, midAt, mid)) continue;
      const a2 = readAmount(tokens, used, midAt + mid.length);
      if (!a2) continue;
      const total = start.length + a1.len + mid.length + a2.len;
      claim(used, i, total);
      matches.push({
        at: i,
        part: {
          term: `size:${a1.termNum}${a1.unit}..${a2.termNum}${a2.unit}`,
          label: `từ ${a1.labelNum} ${a1.unit.toUpperCase()} đến ${a2.labelNum} ${a2.unit.toUpperCase()}`,
        },
      });
      i += total - 1;
      matched = true;
      break;
    }
    if (matched) continue;

    // "từ 10mb trở lên"
    if (matchPhrase(tokens, used, i, ["từ"])) {
      const a = readAmount(tokens, used, i + 1);
      if (a && matchPhrase(tokens, used, i + 1 + a.len, ["trở", "lên"])) {
        const total = 1 + a.len + 2;
        claim(used, i, total);
        matches.push({ at: i, part: { term: `size:>=${a.termNum}${a.unit}`, label: sizeLabel(">=", a) } });
        i += total - 1;
        continue;
      }
    }

    // Word-phrase form: "lớn hơn 10 MB", "under 500kb"...
    for (const [words, op] of SIZE_PREFIXES) {
      if (!matchPhrase(tokens, used, i, words)) continue;
      const a = readAmount(tokens, used, i + words.length);
      if (!a) continue;
      const total = words.length + a.len;
      claim(used, i, total);
      matches.push({ at: i, part: { term: `size:${op}${a.termNum}${a.unit}`, label: sizeLabel(op, a) } });
      i += total - 1;
      matched = true;
      break;
    }
    if (matched) continue;

    // Comparison operator form: ">10mb", "< 500 KB", ">=1.5gb".
    const sym = tokens[i].lower.match(/^(>=?|<=?)(\d+(?:[.,]\d+)?)(bytes?|kb|mb|gb|tb|b)$/);
    if (sym) {
      const op = sym[1] as SizeOp;
      const a: Amount = { termNum: sym[2].replace(",", "."), labelNum: sym[2].replace(".", ","), unit: SIZE_UNITS[sym[3]], len: 1 };
      claim(used, i, 1);
      matches.push({ at: i, part: { term: `size:${op}${a.termNum}${a.unit}`, label: sizeLabel(op, a) } });
      continue;
    }
    const symNum = tokens[i].lower.match(/^(>=?|<=?)(\d+(?:[.,]\d+)?)$/);
    if (symNum && i + 1 < tokens.length && !used[i + 1] && tokens[i + 1].ascii) {
      const unit = SIZE_UNITS[tokens[i + 1].folded];
      if (unit) {
        const op = symNum[1] as SizeOp;
        const a: Amount = { termNum: symNum[2].replace(",", "."), labelNum: symNum[2].replace(".", ","), unit, len: 2 };
        claim(used, i, 2);
        matches.push({ at: i, part: { term: `size:${op}${a.termNum}${a.unit}`, label: sizeLabel(op, a) } });
        i += 1;
        continue;
      }
    }
    if (tokens[i].raw === ">" || tokens[i].raw === ">=" || tokens[i].raw === "<" || tokens[i].raw === "<=") {
      const a = readAmount(tokens, used, i + 1);
      if (a) {
        const op = tokens[i].raw as SizeOp;
        const total = 1 + a.len;
        claim(used, i, total);
        matches.push({ at: i, part: { term: `size:${op}${a.termNum}${a.unit}`, label: sizeLabel(op, a) } });
        i += total - 1;
      }
    }
  }
}

const isoDay = (d: Date): string =>
  `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;

const dateRange = (from: Date, to: Date): string => `dm:${isoDay(from)}..${isoDay(to)}`;

/** Full calendar month (`month` from 1 to 12), in local time. */
const monthRange = (year: number, month: number): string => dateRange(new Date(year, month - 1, 1), new Date(year, month, 0));

/** A Monday-based week (`offset = 0` is this week, `-1` is last week), in local time. */
function weekRange(now: Date, offset: number): string {
  const sinceMonday = (now.getDay() + 6) % 7;
  const d = now.getDate() - sinceMonday + offset * 7;
  return dateRange(new Date(now.getFullYear(), now.getMonth(), d), new Date(now.getFullYear(), now.getMonth(), d + 6));
}

const AGE_UNIT_VI: Record<AgeUnit, string> = { day: "ngày", week: "tuần", month: "tháng", year: "năm" };

const ageTerm = (n: number, unit: AgeUnit, older: boolean): string => `dm:${older ? ">" : ""}${n}${n === 1 ? unit : `${unit}s`}`;

function readPositiveInt(token: Token, allowWordOne = false): number | null {
  if (/^\d+$/.test(token.raw)) {
    const n = Number(token.raw);
    return n >= 1 ? n : null;
  }
  if (allowWordOne && token.ascii && (token.folded === "a" || token.folded === "an" || token.folded === "one")) return 1;
  return null;
}

function readViAgeUnit(token: Token): AgeUnit | null {
  if (wordIs(token, "ngày")) return "day";
  if (wordIs(token, "tuần")) return "week";
  if (wordIs(token, "tháng")) return "month";
  if (wordIs(token, "năm")) return "year";
  return null;
}

const EN_AGE_UNITS: Record<string, AgeUnit> = {
  day: "day",
  days: "day",
  week: "week",
  weeks: "week",
  month: "month",
  months: "month",
  year: "year",
  years: "year",
};

const readEnAgeUnit = (token: Token): AgeUnit | null => (token.ascii ? (EN_AGE_UNITS[token.folded] ?? null) : null);

function readYear(token: Token): number | null {
  if (!/^\d{4}$/.test(token.raw)) return null;
  const y = Number(token.raw);
  return y >= 1970 && y <= 2100 ? y : null;
}

function readMonthNum(token: Token): number | null {
  if (!/^(0?[1-9]|1[0-2])$/.test(token.raw)) return null;
  return Number(token.raw);
}

const EN_MONTHS: Record<string, number> = {
  january: 1,
  jan: 1,
  february: 2,
  feb: 2,
  march: 3,
  mar: 3,
  april: 4,
  apr: 4,
  may: 5,
  june: 6,
  jun: 6,
  july: 7,
  jul: 7,
  august: 8,
  aug: 8,
  september: 9,
  sep: 9,
  sept: 9,
  october: 10,
  oct: 10,
  november: 11,
  nov: 11,
  december: 12,
  dec: 12,
};

const VI_OLDER_PREFIXES: readonly (readonly string[])[] = [
  ["cách", "đây", "hơn"],
  ["cách", "đây", "trên"],
  ["trước", "đây", "hơn"],
  ["cũ", "hơn"],
  ["lâu", "hơn"],
  ["quá"],
  ["hơn"],
  ["trên"],
];

const VI_RECENT_PREFIXES: readonly (readonly string[])[] = [["trong", "vòng"], ["trong"], ["từ"], []];
const VI_RECENT_SUFFIXES: readonly (readonly string[])[] = [["trở", "lại", "đây"], ["gần", "đây"], ["vừa", "qua"], ["qua"]];

const VI_TIME_PREPS: readonly (readonly string[])[] = [["trong"], ["từ"], ["vào"], []];
const EN_TIME_PREPS: readonly (readonly string[])[] = [["in"], ["from"], ["during"], ["of"], []];

function extractTimes(tokens: Token[], used: boolean[], now: Date, matches: Match[]): void {
  const pickMonthYear = (month: number, explicitYear: number | null): number =>
    // A month not yet reached this year refers to last year (modified dates are always in the past).
    explicitYear ?? (month > now.getMonth() + 1 ? now.getFullYear() - 1 : now.getFullYear());

  // 1. "cũ hơn N ngày/tuần/tháng/năm" and English equivalents.
  for (let i = 0; i < tokens.length; i++) {
    if (used[i]) continue;

    let hit = false;
    for (const prefix of VI_OLDER_PREFIXES) {
      if (!matchPhrase(tokens, used, i, prefix)) continue;
      const numAt = i + prefix.length;
      if (numAt + 1 >= tokens.length || used[numAt] || used[numAt + 1]) continue;
      const n = readPositiveInt(tokens[numAt]);
      const unit = readViAgeUnit(tokens[numAt + 1]);
      if (!n || !unit) continue;
      let total = prefix.length + 2;
      if (matchPhrase(tokens, used, i + total, ["trở", "lên"])) total += 2;
      else if (matchPhrase(tokens, used, i + total, ["trước"])) total += 1;
      claim(used, i, total);
      matches.push({ at: i, part: { term: ageTerm(n, unit, true), label: `cũ hơn ${n} ${AGE_UNIT_VI[unit]}` } });
      i += total - 1;
      hit = true;
      break;
    }
    if (hit) continue;

    if (matchPhrase(tokens, used, i, ["older", "than"]) && i + 3 < tokens.length && !used[i + 2] && !used[i + 3]) {
      const n = readPositiveInt(tokens[i + 2], true);
      const unit = readEnAgeUnit(tokens[i + 3]);
      if (n && unit) {
        claim(used, i, 4);
        matches.push({ at: i, part: { term: ageTerm(n, unit, true), label: `cũ hơn ${n} ${AGE_UNIT_VI[unit]}` } });
        i += 3;
        continue;
      }
    }

    for (const prefix of [["more", "than"], ["over"]] as const) {
      if (!matchPhrase(tokens, used, i, prefix)) continue;
      const numAt = i + prefix.length;
      if (numAt + 2 >= tokens.length || used[numAt] || used[numAt + 1] || used[numAt + 2]) continue;
      const n = readPositiveInt(tokens[numAt], true);
      const unit = readEnAgeUnit(tokens[numAt + 1]);
      if (!n || !unit) continue;
      if (!wordIs(tokens[numAt + 2], "ago") && !wordIs(tokens[numAt + 2], "old")) continue;
      const total = prefix.length + 3;
      claim(used, i, total);
      matches.push({ at: i, part: { term: ageTerm(n, unit, true), label: `cũ hơn ${n} ${AGE_UNIT_VI[unit]}` } });
      i += total - 1;
      break;
    }
  }

  // 2. "N ngày/tuần/tháng/năm qua / gần đây" and English equivalents.
  for (let i = 0; i < tokens.length; i++) {
    if (used[i]) continue;

    let hit = false;
    for (const prefix of VI_RECENT_PREFIXES) {
      if (!matchPhrase(tokens, used, i, prefix)) continue;
      const numAt = i + prefix.length;
      if (numAt + 1 >= tokens.length || used[numAt] || used[numAt + 1]) continue;
      const n = readPositiveInt(tokens[numAt]);
      const unit = readViAgeUnit(tokens[numAt + 1]);
      if (!n || !unit) continue;
      const after = numAt + 2;
      let suffixLen = 0;
      for (const suffix of VI_RECENT_SUFFIXES) {
        if (matchPhrase(tokens, used, after, suffix)) {
          suffixLen = suffix.length;
          break;
        }
      }
      // Without a "qua / gần đây" suffix, only match when prefixed by "trong / trong vòng".
      if (!suffixLen && (prefix.length === 0 || prefix[0] === "từ")) continue;
      const total = prefix.length + 2 + suffixLen;
      claim(used, i, total);
      matches.push({ at: i, part: { term: ageTerm(n, unit, false), label: `sửa trong ${n} ${AGE_UNIT_VI[unit]} qua` } });
      i += total - 1;
      hit = true;
      break;
    }
    if (hit) continue;

    // English: "[in|within|during|over] [the] (last|past) N units" or
    // "(within|less than|under) [the] N units [ago]".
    let pos = i;
    let hasWithin = false;
    if (matchPhrase(tokens, used, pos, ["less", "than"])) {
      hasWithin = true;
      pos += 2;
    } else if (pos < tokens.length && !used[pos]) {
      const t = tokens[pos];
      if (wordIs(t, "within") || wordIs(t, "under")) {
        hasWithin = true;
        pos += 1;
      } else if (wordIs(t, "in") || wordIs(t, "during") || wordIs(t, "over") || wordIs(t, "for")) {
        pos += 1;
      }
    }
    if (pos < tokens.length && !used[pos] && wordIs(tokens[pos], "the")) pos += 1;
    let hasLastPast = false;
    if (pos < tokens.length && !used[pos] && (wordIs(tokens[pos], "last") || wordIs(tokens[pos], "past"))) {
      hasLastPast = true;
      pos += 1;
    }
    if ((hasLastPast || hasWithin) && pos + 1 < tokens.length && !used[pos] && !used[pos + 1]) {
      const n = readPositiveInt(tokens[pos], hasWithin && !hasLastPast);
      const unit = readEnAgeUnit(tokens[pos + 1]);
      if (n && unit) {
        let end = pos + 2;
        if (hasWithin && !hasLastPast && end < tokens.length && !used[end] && wordIs(tokens[end], "ago")) end += 1;
        claim(used, i, end - i);
        matches.push({ at: i, part: { term: ageTerm(n, unit, false), label: `sửa trong ${n} ${AGE_UNIT_VI[unit]} qua` } });
        i = end - 1;
      }
    }
  }

  // 3. Specific month ("tháng 3", "tháng 3 năm 2025", "tháng 3/2025", "March", "in May 2025").
  for (let i = 0; i < tokens.length; i++) {
    if (used[i]) continue;

    let hit = false;
    for (const prep of VI_TIME_PREPS) {
      if (!matchPhrase(tokens, used, i, [...prep, "tháng"])) continue;
      const valAt = i + prep.length + 1;
      if (valAt >= tokens.length || used[valAt]) continue;

      // "tháng 3/2025" or "tháng 03-2025"
      const slash = tokens[valAt].raw.match(/^(0?[1-9]|1[0-2])[/-](\d{4})$/);
      if (slash) {
        const month = Number(slash[1]);
        const year = Number(slash[2]);
        if (year >= 1970 && year <= 2100) {
          const total = prep.length + 2;
          claim(used, i, total);
          matches.push({ at: i, part: { term: monthRange(year, month), label: `sửa tháng ${month}/${year}` } });
          i += total - 1;
          hit = true;
          break;
        }
      }

      const month = readMonthNum(tokens[valAt]);
      if (!month) continue;
      let explicitYear: number | null = null;
      let extra = 0;
      if (matchPhrase(tokens, used, valAt + 1, ["năm"]) && valAt + 2 < tokens.length && !used[valAt + 2]) {
        explicitYear = readYear(tokens[valAt + 2]);
        if (explicitYear !== null) extra = 2;
      } else if (valAt + 1 < tokens.length && !used[valAt + 1]) {
        explicitYear = readYear(tokens[valAt + 1]);
        if (explicitYear !== null) extra = 1;
      }
      const year = pickMonthYear(month, explicitYear);
      const total = prep.length + 2 + extra;
      claim(used, i, total);
      matches.push({ at: i, part: { term: monthRange(year, month), label: `sửa tháng ${month}/${year}` } });
      i += total - 1;
      hit = true;
      break;
    }
    if (hit) continue;

    // English: "[in|from|during|of] March [2025]" ("may" requires a preposition or year to avoid
    // colliding with "máy/may").
    for (const prep of EN_TIME_PREPS) {
      if (!matchPhrase(tokens, used, i, prep)) continue;
      const mAt = i + prep.length;
      if (mAt >= tokens.length || used[mAt] || !tokens[mAt].ascii) continue;
      const month = EN_MONTHS[tokens[mAt].folded];
      if (!month) continue;
      let explicitYear: number | null = null;
      let extra = 0;
      if (mAt + 1 < tokens.length && !used[mAt + 1]) {
        explicitYear = readYear(tokens[mAt + 1]);
        if (explicitYear !== null) extra = 1;
      }
      if (tokens[mAt].folded === "may" && prep.length === 0 && explicitYear === null) continue;
      const year = pickMonthYear(month, explicitYear);
      const total = prep.length + 1 + extra;
      claim(used, i, total);
      matches.push({ at: i, part: { term: monthRange(year, month), label: `sửa tháng ${month}/${year}` } });
      i += total - 1;
      break;
    }
  }

  // 4. Relative calendar ranges from `now` (Monday week start, local time).
  const prevMonth = new Date(now.getFullYear(), now.getMonth() - 1, 1);
  const calendar: readonly [readonly string[], () => Part][] = [
    [["ngày", "hôm", "nay"], () => ({ term: "dm:today", label: "sửa hôm nay" })],
    [["ngày", "hôm", "qua"], () => ({ term: "dm:yesterday", label: "sửa hôm qua" })],
    [["hôm", "nay"], () => ({ term: "dm:today", label: "sửa hôm nay" })],
    [["hôm", "qua"], () => ({ term: "dm:yesterday", label: "sửa hôm qua" })],
    [["tuần", "vừa", "rồi"], () => ({ term: weekRange(now, -1), label: "sửa tuần trước" })],
    [["tuần", "này"], () => ({ term: weekRange(now, 0), label: "sửa tuần này" })],
    [["tuần", "trước"], () => ({ term: weekRange(now, -1), label: "sửa tuần trước" })],
    [["tuần", "rồi"], () => ({ term: weekRange(now, -1), label: "sửa tuần trước" })],
    [["tháng", "vừa", "rồi"], () => ({ term: monthRange(prevMonth.getFullYear(), prevMonth.getMonth() + 1), label: "sửa tháng trước" })],
    [["tháng", "này"], () => ({ term: monthRange(now.getFullYear(), now.getMonth() + 1), label: "sửa tháng này" })],
    [["tháng", "trước"], () => ({ term: monthRange(prevMonth.getFullYear(), prevMonth.getMonth() + 1), label: "sửa tháng trước" })],
    [["tháng", "rồi"], () => ({ term: monthRange(prevMonth.getFullYear(), prevMonth.getMonth() + 1), label: "sửa tháng trước" })],
    [["năm", "vừa", "rồi"], () => ({ term: `dm:${now.getFullYear() - 1}`, label: "sửa năm ngoái" })],
    [["năm", "nay"], () => ({ term: `dm:${now.getFullYear()}`, label: "sửa năm nay" })],
    [["năm", "ngoái"], () => ({ term: `dm:${now.getFullYear() - 1}`, label: "sửa năm ngoái" })],
    [["năm", "trước"], () => ({ term: `dm:${now.getFullYear() - 1}`, label: "sửa năm ngoái" })],
    [["năm", "rồi"], () => ({ term: `dm:${now.getFullYear() - 1}`, label: "sửa năm ngoái" })],
    [["today"], () => ({ term: "dm:today", label: "sửa hôm nay" })],
    [["yesterday"], () => ({ term: "dm:yesterday", label: "sửa hôm qua" })],
    [["this", "week"], () => ({ term: weekRange(now, 0), label: "sửa tuần này" })],
    [["last", "week"], () => ({ term: weekRange(now, -1), label: "sửa tuần trước" })],
    [["previous", "week"], () => ({ term: weekRange(now, -1), label: "sửa tuần trước" })],
    [["this", "month"], () => ({ term: monthRange(now.getFullYear(), now.getMonth() + 1), label: "sửa tháng này" })],
    [["last", "month"], () => ({ term: monthRange(prevMonth.getFullYear(), prevMonth.getMonth() + 1), label: "sửa tháng trước" })],
    [["previous", "month"], () => ({ term: monthRange(prevMonth.getFullYear(), prevMonth.getMonth() + 1), label: "sửa tháng trước" })],
    [["this", "year"], () => ({ term: `dm:${now.getFullYear()}`, label: "sửa năm nay" })],
    [["last", "year"], () => ({ term: `dm:${now.getFullYear() - 1}`, label: "sửa năm ngoái" })],
    [["previous", "year"], () => ({ term: `dm:${now.getFullYear() - 1}`, label: "sửa năm ngoái" })],
  ];

  for (let i = 0; i < tokens.length; i++) {
    if (used[i]) continue;
    let hit = false;
    for (const [words, build] of calendar) {
      const preps = isAscii(words[0]) ? EN_TIME_PREPS : VI_TIME_PREPS;
      for (const prep of preps) {
        if (!matchPhrase(tokens, used, i, [...prep, ...words])) continue;
        const total = prep.length + words.length;
        claim(used, i, total);
        matches.push({ at: i, part: build() });
        i += total - 1;
        hit = true;
        break;
      }
      if (hit) break;
    }
  }

  // 5. Specific year: "năm 2025", "in 2025", "from 2025", "year 2025".
  const yearPrefixes: readonly (readonly string[])[] = [
    ["trong", "năm"],
    ["từ", "năm"],
    ["vào", "năm"],
    ["năm"],
    ["in", "year"],
    ["in"],
    ["from"],
    ["during"],
    ["year"],
  ];
  for (let i = 0; i < tokens.length; i++) {
    if (used[i]) continue;
    for (const prefix of yearPrefixes) {
      if (!matchPhrase(tokens, used, i, prefix)) continue;
      const yAt = i + prefix.length;
      if (yAt >= tokens.length || used[yAt]) continue;
      const year = readYear(tokens[yAt]);
      if (year === null) continue;
      const total = prefix.length + 1;
      claim(used, i, total);
      matches.push({ at: i, part: { term: `dm:${year}`, label: `sửa năm ${year}` } });
      i += total - 1;
      break;
    }
  }
}

const LARGE_PHRASES: readonly (readonly string[])[] = [
  ["dung", "lượng", "lớn"],
  ["kích", "thước", "lớn"],
  ["tập", "tin", "lớn"],
  ["file", "lớn"],
  ["tệp", "lớn"],
  ["file", "nặng"],
  ["tệp", "nặng"],
  ["large", "files"],
  ["large", "file"],
  ["big", "files"],
  ["big", "file"],
  ["huge", "files"],
  ["huge", "file"],
  ["large"],
  ["huge"],
];

function extractLargeShortcut(tokens: Token[], used: boolean[], matches: Match[]): void {
  for (let i = 0; i < tokens.length; i++) {
    if (used[i]) continue;
    for (const words of LARGE_PHRASES) {
      if (!matchPhrase(tokens, used, i, words)) continue;
      // Avoid matching part of an incomplete comparison phrase like "file lớn hơn...".
      const next = tokens[i + words.length];
      if (next && wordIs(next, "hơn")) continue;
      claim(used, i, words.length);
      matches.push({ at: i, part: { term: "size:>100mb", label: "lớn hơn 100 MB" } });
      i += words.length - 1;
      break;
    }
  }
}

interface KindDef {
  phrases: readonly (readonly string[])[];
  term: string;
  label: string;
}

const KINDS: readonly KindDef[] = [
  {
    phrases: [["hình", "ảnh"], ["ảnh", "chụp"], ["ảnh"], ["hình"], ["photo"], ["photos"], ["image"], ["images"], ["picture"], ["pictures"], ["pic"], ["pics"]],
    term: "ext:jpg;jpeg;png;gif;webp;bmp;svg;heic;tif;tiff",
    label: "ảnh",
  },
  {
    phrases: [["video"], ["videos"], ["phim"], ["movie"], ["movies"], ["clip"], ["clips"]],
    term: "ext:mp4;mkv;avi;mov;wmv;webm;m4v;flv",
    label: "video",
  },
  {
    phrases: [["âm", "thanh"], ["nhạc"], ["music"], ["audio"], ["song"], ["songs"]],
    term: "ext:mp3;wav;flac;m4a;aac;ogg;wma",
    label: "âm thanh",
  },
  {
    phrases: [["tài", "liệu"], ["văn", "bản"], ["document"], ["documents"], ["docs"]],
    term: "ext:pdf;doc;docx;xls;xlsx;ppt;pptx;txt;rtf;odt;ods;odp;md",
    label: "tài liệu",
  },
  {
    phrases: [["pdf"], ["pdfs"]],
    term: "ext:pdf",
    label: "file PDF",
  },
  {
    phrases: [["word"]],
    term: "ext:doc;docx",
    label: "file Word",
  },
  {
    phrases: [["bảng", "tính"], ["excel"], ["spreadsheet"], ["spreadsheets"]],
    term: "ext:xls;xlsx;xlsm;csv;ods",
    label: "bảng tính",
  },
  {
    phrases: [["trình", "chiếu"], ["powerpoint"], ["slide"], ["slides"], ["presentation"], ["presentations"]],
    term: "ext:ppt;pptx;odp",
    label: "trình chiếu",
  },
  {
    phrases: [["tập", "tin", "nén"], ["file", "nén"], ["tệp", "nén"], ["zip"], ["archive"], ["archives"], ["compressed"]],
    term: "ext:zip;rar;7z;tar;gz;tgz;bz2;xz;zst",
    label: "file nén",
  },
  {
    phrases: [["bộ", "cài", "đặt"], ["file", "cài", "đặt"], ["tệp", "cài", "đặt"], ["bộ", "cài"], ["file", "cài"], ["installer"], ["installers"]],
    term: "ext:exe;msi;msix",
    label: "bộ cài",
  },
  {
    phrases: [["thư", "mục"], ["folder"], ["folders"], ["directory"], ["directories"]],
    term: "folder:",
    label: "thư mục",
  },
];

// Sort all file-type phrases by descending length so multi-word phrases beat single words.
const KIND_PATTERNS = KINDS.flatMap((kind) =>
  kind.phrases.map((words) => ({
    words,
    term: kind.term,
    label: kind.label,
    exts: kind.term.startsWith("ext:") ? new Set(kind.term.slice(4).split(";")) : undefined,
  })),
).sort((a, b) => b.words.length - a.words.length);

function extractKinds(tokens: Token[], used: boolean[], matches: Match[]): void {
  for (let i = 0; i < tokens.length; i++) {
    if (used[i]) continue;
    for (const pat of KIND_PATTERNS) {
      if (!matchPhrase(tokens, used, i, pat.words)) continue;
      claim(used, i, pat.words.length);
      matches.push({ at: i, part: { term: pat.term, label: pat.label }, exts: pat.exts });
      i += pat.words.length - 1;
      break;
    }
  }
}

const FILLER_PHRASES: readonly (readonly string[])[] = [
  ["tìm", "kiếm"],
  ["tất", "cả"],
  ["toàn", "bộ"],
  ["tập", "tin"],
  ["chỉnh", "sửa"],
  ["cập", "nhật"],
  ["thay", "đổi"],
  ["đã", "sửa"],
  ["đã", "tạo"],
  ["đã", "lưu"],
  ["được", "tạo"],
  ["được", "lưu"],
  ["có", "tên"],
  ["tên", "là"],
  ["tên", "có"],
  ["chứa", "từ"],
  ["có", "chữ"],
  ["dung", "lượng"],
  ["kích", "thước"],
  ["ngày", "sửa"],
  ["cho", "tôi"],
  ["giúp", "tôi"],
  ["của", "mình"],
  ["hiển", "thị"],
  ["hiện", "thị"],
  ["liệt", "kê"],
  ["ở", "trong"],
  ["show", "me"],
  ["find", "me"],
  ["with", "name"],
];

const FILLER_WORDS: readonly string[] = [
  "tìm",
  "các",
  "những",
  "file",
  "tệp",
  "của",
  "tôi",
  "được",
  "sửa",
  "từ",
  "trong",
  "vào",
  "có",
  "và",
  "nào",
  "the",
  "my",
  "find",
  "all",
  "files",
  "that",
  "were",
  "was",
  "are",
  "is",
  "been",
  "modified",
  "edited",
  "updated",
  "changed",
  "created",
  "saved",
  "from",
  "of",
  "with",
  "show",
  "list",
  "search",
  "for",
  "get",
  "named",
  "called",
  "containing",
  "and",
  "items",
  "item",
];

function dropFillers(tokens: Token[], used: boolean[]): void {
  for (let i = 0; i < tokens.length; i++) {
    if (used[i]) continue;
    for (const phrase of FILLER_PHRASES) {
      if (!matchPhrase(tokens, used, i, phrase)) continue;
      claim(used, i, phrase.length);
      i += phrase.length - 1;
      break;
    }
  }
  for (let i = 0; i < tokens.length; i++) {
    if (used[i]) continue;
    if (FILLER_WORDS.some((word) => wordIs(tokens[i], word))) used[i] = true;
  }
}

function isStrictSuperset(big: Set<string>, small: Set<string>): boolean {
  if (big.size <= small.size) return false;
  for (const item of small) {
    if (!big.has(item)) return false;
  }
  return true;
}

/**
 * Convert a natural Vietnamese or English query into app search syntax fragments.
 * Returns `null` when the query already uses search syntax (`:`, `|`, `!`, `*`) or contains no
 * recognized filters beyond a filename.
 */
export function understand(sentence: string, now: Date = new Date()): Part[] | null {
  if (!sentence.trim() || /[:|!*]/.test(sentence)) return null;
  const tokens = tokenize(sentence);
  if (!tokens.length) return null;

  const used = new Array<boolean>(tokens.length).fill(false);
  const matches: Match[] = [];

  // Parse size comparisons first so "file lớn hơn 10mb" isn't split by "file lớn".
  extractSizes(tokens, used, matches);
  extractTimes(tokens, used, now, matches);
  extractLargeShortcut(tokens, used, matches);
  extractKinds(tokens, used, matches);

  if (!matches.length) return null;

  dropFillers(tokens, used);

  // Keep query order, drop duplicate filters, and drop broader extension groups (e.g. "tài liệu pdf"
  // keeps only ext:pdf).
  matches.sort((a, b) => a.at - b.at);
  const seen = new Set<string>();
  const kept = matches.filter((m) => {
    if (seen.has(m.part.term)) return false;
    if (m.exts && matches.some((other) => other.exts && isStrictSuperset(m.exts!, other.exts))) return false;
    seen.add(m.part.term);
    return true;
  });

  const parts: Part[] = kept.map((m) => m.part);
  for (let i = 0; i < tokens.length; i++) {
    if (used[i]) continue;
    const word = tokens[i].raw.replace(/^[<>=]+|[<>=]+$/g, "");
    if (word) parts.push({ term: word, label: `tên có “${word}”` });
  }
  return parts;
}
