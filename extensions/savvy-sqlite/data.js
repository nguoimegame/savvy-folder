// Database reader logic, with no DOM interaction.

export const quote = (name) => `"${name.replaceAll('"', '""')}"`;

/** Open an in-memory copy; the original file is never written to. */
export function openDatabase(sql, bytes) {
  if (new TextDecoder().decode(bytes.subarray(0, 15)) !== "SQLite format 3") throw new Error("File này không phải cơ sở dữ liệu SQLite, hoặc đã được mã hóa.");
  // WAL mode needs companion -wal and -shm files. Patch these two bytes in the copy so the main
  // file can be opened standalone.
  if (bytes[18] === 2) bytes[18] = bytes[19] = 1;
  return new sql.Database(bytes);
}

/** All rows of a query. Large integers keep full precision via BigInt. */
export function rowsOf(db, query, params = []) {
  const statement = db.prepare(query, params);
  try {
    const rows = [];
    while (statement.step()) rows.push(statement.get(null, { useBigInt: true }));
    return rows;
  } finally {
    statement.free();
  }
}

export const tablesOf = (db) =>
  rowsOf(db, "SELECT name, type FROM sqlite_master WHERE type IN ('table', 'view') AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\' ORDER BY type, name COLLATE NOCASE").map(([name, type]) => ({ name, view: type === "view" }));

export const columnsOf = (db, table) => rowsOf(db, `PRAGMA table_xinfo(${quote(table)})`).filter((c) => Number(c[6]) !== 1).map((c) => ({ name: c[1], type: c[2], key: Number(c[5]) > 0 }));

export const pageOf = (db, table, from, count) => rowsOf(db, `SELECT * FROM ${quote(table)} LIMIT ${count} OFFSET ${from}`);
