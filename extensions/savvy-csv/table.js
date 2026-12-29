// Đọc CSV và sắp xếp cột. Không đụng tới trang, nên test chạy riêng được.

export function parseCsv(text, separator) {
  const rows = [];
  let row = [];
  let i = 0;
  while (i < text.length) {
    let cell = "";
    if (text[i] === '"') {
      // Trong ngoặc kép: "" là một dấu ngoặc, dấu phân cách và xuống dòng là chữ thường.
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
 * Dấu phân cách cho nhiều dòng có cùng số cột nhất. Bằng nhau thì dấu phẩy thua: "1,5;2,5" là hai số
 * thập phân, vì Excel tiếng Việt lưu bằng dấu chấm phẩy.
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

/** Cả bảng. `cut` nghĩa là file bị cắt giữa chừng, nên dòng cuối không đủ và bị bỏ. */
export function readTable(source, { ext, cut }) {
  let text = source.replace(/^\ufeff/, "");
  // Excel cho phép dòng đầu `sep=;` để khai báo dấu phân cách.
  const declared = /^sep=(.)\r?\n/i.exec(text);
  if (declared) text = text.slice(declared[0].length);
  const separator = declared?.[1] ?? (ext === "tsv" ? "\t" : findSeparator(text));
  const rows = parseCsv(text, separator);
  if (cut && rows.length > 1) rows.pop();
  const columns = rows.reduce((most, row) => Math.max(most, row.length), 0);
  return { head: rows[0] ?? [], rows: rows.slice(1), columns, separator };
}

/**
 * Giá trị số của một cột, hoặc `null` nếu có ô không phải số. Ô trống là `undefined`.
 * "1.234" tự nó mơ hồ; nếu mọi ô có dấu đều chia nhóm ba chữ số thì coi là hàng nghìn, trừ "0,125".
 */
export function numbersIn(cells, separator = ",") {
  const values = cells.map((cell) => cell.replace(/[\s%$€₫đ]/g, ""));
  const filled = values.filter(Boolean);
  if (!filled.length) return null;
  const every = (mark, pattern) => filled.some((v) => v.includes(mark)) && filled.every((v) => !v.includes(mark) || pattern.test(v));
  const dotGroups = every(".", /^[-+]?[1-9]\d{0,2}(\.\d{3})+(,\d+)?$/);
  // File ngăn cột bằng ";" thì dấu phẩy là phần lẻ, trừ khi có ô chắc chắn viết kiểu Mỹ.
  const american = separator !== ";" || filled.some((v) => /^[-+]?\d{1,3}((,\d{3}){2,}|(,\d{3})+\.\d+)$/.test(v));
  const commaGroups = !dotGroups && american && every(",", /^[-+]?[1-9]\d{0,2}(,\d{3})+(\.\d+)?$/);
  const parsed = values.map((v) => {
    if (!v) return undefined;
    const plain = dotGroups ? v.replaceAll(".", "").replace(",", ".") : commaGroups ? v.replaceAll(",", "") : v.replace(",", ".");
    return /^[-+]?(\d+\.?\d*|\.\d+)(e[-+]?\d+)?$/i.test(plain) ? Number(plain) : NaN;
  });
  return parsed.some(Number.isNaN) ? null : parsed;
}

/** Thứ tự dòng khi sắp theo `column`; ô trống luôn ở cuối, dòng bằng nhau giữ thứ tự cũ. */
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
