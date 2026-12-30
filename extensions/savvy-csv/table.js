// CSV parsing and column sorting. Touches no DOM so tests can run standalone.

export function parseCsv(text, separator) {
  const rows = [];
  let row = [];
  let i = 0;
  while (i < text.length) {
    let cell = "";
    if (text[i] === '"') {
      // Inside double quotes: "" is a literal quote, while delimiters and newlines are plain text.
      for (i++; i < text.length; ) {
        const end = text.indexOf('"', i);
        if (end < 0) {
          cell += text.slice(i);
          i = text.length;
        } else if (text[end + 1] === '"') {
          cell += text.slice(i, end + 1);
          i = end + 2;
        } else {
          cell += text.slice(i, end);
          i = end + 1;
          break;
        }
      }
    }
    const from = i;
    while (i < text.length && text[i] !== separator && text[i] !== "\n" && text[i] !== "\r") i++;
    row.push(cell + text.slice(from, i));
    if (text[i] === separator) {
      i++;
      if (i < text.length) continue;
      row.push("");
    } else if (text[i] === "\r" && text[i + 1] === "\n") i += 2;
    else i++;
    if (row.length > 1 || row[0] !== "") rows.push(row);
    row = [];
  }
  return rows;
}

/**
 * Delimiter yielding the most rows with the same column count. On a tie, comma loses: "1,5;2,5"
 * is two decimals, because Vietnamese Excel saves using semicolons.
 */
export function findSeparator(text) {
  const head = text.slice(0, 20_000);
  let best = { separator: ",", rows: 0, columns: 1 };
  for (const separator of [";", "\t", "|", ","]) {
    const counts = new Map();
    for (const { length } of parseCsv(head, separator)) if (length > 1) counts.set(length, (counts.get(length) ?? 0) + 1);
    for (const [columns, rows] of counts) {
      if (rows > best.rows || (rows === best.rows && separator === best.separator && columns > best.columns)) best = { separator, rows, columns };
    }
  }
  return best.separator;
}

/** Full table. `cut` means the file was truncated mid-read, so the incomplete last row is dropped. */
export function readTable(source, { ext, cut }) {
  let text = source.replace(/^\ufeff/, "");
  // Excel allows a leading `sep=;` line to declare the delimiter.
  const declared = /^sep=(.)\r?\n/i.exec(text);
  if (declared) text = text.slice(declared[0].length);
  const separator = declared?.[1] ?? (ext === "tsv" ? "\t" : findSeparator(text));
  const rows = parseCsv(text, separator);
  if (cut && rows.length > 1) rows.pop();
  const columns = rows.reduce((most, row) => Math.max(most, row.length), 0);
  return { head: rows[0] ?? [], rows: rows.slice(1), columns, separator };
}

/**
 * Numeric values for a column, or `null` if any cell is non-numeric. Blank cells are `undefined`.
 * "1.234" is ambiguous on its own; if every punctuated cell groups three digits, treat it as a
 * thousands separator, except for "0,125".
 */
export function numbersIn(cells, separator = ",") {
  const values = cells.map((cell) => cell.replace(/[\s%$€₫đ]/g, ""));
  const filled = values.filter(Boolean);
  if (!filled.length) return null;
  const every = (mark, pattern) => filled.some((v) => v.includes(mark)) && filled.every((v) => !v.includes(mark) || pattern.test(v));
  const dotGroups = every(".", /^[-+]?[1-9]\d{0,2}(\.\d{3})+(,\d+)?$/);
  // Files delimited by ";" use comma for the decimal part, unless a cell is clearly US-formatted.
  const american = separator !== ";" || filled.some((v) => /^[-+]?\d{1,3}((,\d{3}){2,}|(,\d{3})+\.\d+)$/.test(v));
  const commaGroups = !dotGroups && american && every(",", /^[-+]?[1-9]\d{0,2}(,\d{3})+(\.\d+)?$/);
  const parsed = values.map((v) => {
    if (!v) return undefined;
    const plain = dotGroups ? v.replaceAll(".", "").replace(",", ".") : commaGroups ? v.replaceAll(",", "") : v.replace(",", ".");
    return /^[-+]?(\d+\.?\d*|\.\d+)(e[-+]?\d+)?$/i.test(plain) ? Number(plain) : NaN;
  });
  return parsed.some(Number.isNaN) ? null : parsed;
}

/** Row order when sorted by `column`; blank cells always go last, and equal rows keep old order. */
export function sortedOrder(rows, column, descending, separator) {
  const cells = rows.map((row) => (row[column] ?? "").trim());
  const numbers = numbersIn(cells, separator);
  const { compare } = new Intl.Collator("vi", { numeric: true });
  const empty = (i) => (numbers ? numbers[i] === undefined : !cells[i]);
  const sign = descending ? -1 : 1;
  return rows
    .map((_, i) => i)
    .sort((a, b) => {
      if (empty(a) || empty(b)) return Number(empty(a)) - Number(empty(b));
      return sign * (numbers ? numbers[a] - numbers[b] : compare(cells[a], cells[b]));
    });
}
