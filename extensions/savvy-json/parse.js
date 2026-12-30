// Non-recursive JSON and JSONL parser preserving key order, duplicate keys, and raw number text.

const STATE_VALUE = 0;
const STATE_ARRAY = 1;
const STATE_KEY = 2;
const STATE_AFTER = 3;

function isDigit(code) {
  return code >= 48 && code <= 57;
}

function hexValue(code) {
  if (code >= 48 && code <= 57) return code - 48;
  if (code >= 65 && code <= 70) return code - 55;
  if (code >= 97 && code <= 102) return code - 87;
  return -1;
}

/** Converts a character offset to 1-based line and column, computed only on error. */
function locate(text, pos) {
  let line = 1;
  let column = 1;
  for (let i = 0; i < pos; i++) {
    const ch = text.charCodeAt(i);
    if (ch === 10) {
      line++;
      column = 1;
    } else if (ch === 13) {
      line++;
      column = 1;
      if (i + 1 < pos && text.charCodeAt(i + 1) === 10) i++;
    } else {
      column++;
    }
  }
  return { line, column };
}

/** Parses a JSON document; accepts comments, trailing commas, and truncated files. */
export function parseJson(source, { cut = false } = {}) {
  const text = source.charCodeAt(0) === 0xfeff ? source.slice(1) : source;
  const len = text.length;
  const stack = [];
  let root;
  let pendingKey = null;
  let state = STATE_VALUE;
  let i = 0;

  const fail = (pos) => ({ value: undefined, error: locate(text, pos) });

  function attach(node) {
    if (!stack.length) {
      root = node;
      return;
    }
    const top = stack[stack.length - 1];
    if (top.type === "array") {
      top.items.push(node);
    } else {
      top.entries.push([pendingKey, node]);
      pendingKey = null;
    }
  }

  /** Skips whitespace and comments; returns -1 if valid, otherwise the error offset. */
  function skip() {
    while (i < len) {
      const ch = text.charCodeAt(i);
      if (ch === 32 || ch === 9 || ch === 10 || ch === 13) {
        i++;
      } else if (ch === 47) {
        if (i + 1 >= len) {
          if (cut) i = len;
          return -1;
        }
        const next = text.charCodeAt(i + 1);
        if (next === 47) {
          i += 2;
          while (i < len && text.charCodeAt(i) !== 10 && text.charCodeAt(i) !== 13) i++;
        } else if (next === 42) {
          i += 2;
          let closed = false;
          while (i + 1 < len) {
            if (text.charCodeAt(i) === 42 && text.charCodeAt(i + 1) === 47) {
              i += 2;
              closed = true;
              break;
            }
            i++;
          }
          if (!closed) {
            if (cut) {
              i = len;
              return -1;
            }
            return len;
          }
        } else {
          return -1;
        }
      } else {
        return -1;
      }
    }
    return -1;
  }

  function readString() {
    i++;
    let out = "";
    let from = i;
    while (i < len) {
      const ch = text.charCodeAt(i);
      if (ch === 34) {
        out += text.slice(from, i);
        i++;
        return { value: out };
      }
      if (ch < 32) return { errPos: i };
      if (ch === 92) {
        out += text.slice(from, i);
        i++;
        if (i >= len) return cut ? { value: out, truncated: true } : { errPos: len };
        const esc = text.charCodeAt(i);
        if (esc === 34) out += '"';
        else if (esc === 92) out += "\\";
        else if (esc === 47) out += "/";
        else if (esc === 98) out += "\b";
        else if (esc === 102) out += "\f";
        else if (esc === 110) out += "\n";
        else if (esc === 114) out += "\r";
        else if (esc === 116) out += "\t";
        else if (esc === 117) {
          let code = 0;
          for (let k = 1; k <= 4; k++) {
            if (i + k >= len) return cut ? { value: out, truncated: true } : { errPos: len };
            const hex = hexValue(text.charCodeAt(i + k));
            if (hex < 0) return { errPos: i + k };
            code = (code << 4) | hex;
          }
          out += String.fromCharCode(code);
          i += 4;
        } else {
          return { errPos: i };
        }
        i++;
        from = i;
      } else {
        i++;
      }
    }
    return cut ? { value: out + text.slice(from, len), truncated: true } : { errPos: len };
  }

  function readNumber() {
    const start = i;
    if (text.charCodeAt(i) === 45) {
      i++;
      if (i >= len) return cut ? { truncated: true } : { errPos: len };
    }
    const first = text.charCodeAt(i);
    if (first === 48) {
      i++;
      if (i < len && isDigit(text.charCodeAt(i))) return { errPos: i };
    } else if (first >= 49 && first <= 57) {
      i++;
      while (i < len && isDigit(text.charCodeAt(i))) i++;
    } else {
      return { errPos: i };
    }
    if (i < len && text.charCodeAt(i) === 46) {
      i++;
      if (i >= len) return cut ? { truncated: true } : { errPos: len };
      if (!isDigit(text.charCodeAt(i))) return { errPos: i };
      while (i < len && isDigit(text.charCodeAt(i))) i++;
    }
    if (i < len && (text.charCodeAt(i) === 101 || text.charCodeAt(i) === 69)) {
      i++;
      if (i < len && (text.charCodeAt(i) === 43 || text.charCodeAt(i) === 45)) i++;
      if (i >= len) return cut ? { truncated: true } : { errPos: len };
      if (!isDigit(text.charCodeAt(i))) return { errPos: i };
      while (i < len && isDigit(text.charCodeAt(i))) i++;
    }
    // EOF right after a number in a truncated file: the number may be incomplete and display wrong.
    if (cut && i >= len) return { truncated: true };
    return { node: { type: "number", text: text.slice(start, i) } };
  }

  function readLiteral(word, node) {
    for (let k = 0; k < word.length; k++) {
      if (i + k >= len) return cut ? { truncated: true } : { errPos: len };
      if (text.charCodeAt(i + k) !== word.charCodeAt(k)) return { errPos: i + k };
    }
    i += word.length;
    return { node };
  }

  while (true) {
    const skipErr = skip();
    if (skipErr >= 0) return fail(skipErr);

    if (state === STATE_AFTER) {
      if (!stack.length) {
        if (i >= len) return { value: root, error: undefined };
        return fail(i);
      }
      if (i >= len) return cut ? { value: root, error: undefined } : fail(len);
      const top = stack[stack.length - 1];
      const ch = text.charCodeAt(i);
      if (ch === 44) {
        i++;
        state = top.type === "array" ? STATE_ARRAY : STATE_KEY;
      } else if (ch === 93 && top.type === "array") {
        i++;
        stack.pop();
      } else if (ch === 125 && top.type === "object") {
        i++;
        stack.pop();
      } else {
        return fail(i);
      }
      continue;
    }

    if (i >= len) return cut ? { value: root, error: undefined } : fail(len);

    if (state === STATE_KEY) {
      const ch = text.charCodeAt(i);
      if (ch === 125) {
        i++;
        stack.pop();
        state = STATE_AFTER;
        continue;
      }
      if (ch !== 34) return fail(i);
      const key = readString();
      if (key.errPos !== undefined) return fail(key.errPos);
      if (key.truncated) return { value: root, error: undefined };
      const colonSkipErr = skip();
      if (colonSkipErr >= 0) return fail(colonSkipErr);
      if (i >= len) return cut ? { value: root, error: undefined } : fail(len);
      if (text.charCodeAt(i) !== 58) return fail(i);
      i++;
      pendingKey = key.value;
      state = STATE_VALUE;
      continue;
    }

    if (state === STATE_ARRAY && text.charCodeAt(i) === 93) {
      i++;
      stack.pop();
      state = STATE_AFTER;
      continue;
    }

    const ch = text.charCodeAt(i);
    if (ch === 123) {
      i++;
      const node = { type: "object", entries: [] };
      attach(node);
      stack.push(node);
      state = STATE_KEY;
    } else if (ch === 91) {
      i++;
      const node = { type: "array", items: [] };
      attach(node);
      stack.push(node);
      state = STATE_ARRAY;
    } else if (ch === 34) {
      const str = readString();
      if (str.errPos !== undefined) return fail(str.errPos);
      attach({ type: "string", value: str.value });
      if (str.truncated) return { value: root, error: undefined };
      state = STATE_AFTER;
    } else if (ch === 116) {
      const lit = readLiteral("true", { type: "boolean", value: true });
      if (lit.errPos !== undefined) return fail(lit.errPos);
      if (lit.truncated) return { value: root, error: undefined };
      attach(lit.node);
      state = STATE_AFTER;
    } else if (ch === 102) {
      const lit = readLiteral("false", { type: "boolean", value: false });
      if (lit.errPos !== undefined) return fail(lit.errPos);
      if (lit.truncated) return { value: root, error: undefined };
      attach(lit.node);
      state = STATE_AFTER;
    } else if (ch === 110) {
      const lit = readLiteral("null", { type: "null" });
      if (lit.errPos !== undefined) return fail(lit.errPos);
      if (lit.truncated) return { value: root, error: undefined };
      attach(lit.node);
      state = STATE_AFTER;
    } else if (ch === 45 || isDigit(ch)) {
      const num = readNumber();
      if (num.errPos !== undefined) return fail(num.errPos);
      if (num.truncated) return { value: root, error: undefined };
      attach(num.node);
      state = STATE_AFTER;
    } else {
      return fail(i);
    }
  }
}

/** Parses a JSONL/NDJSON file: each non-empty line is one JSON value. */
export function parseLines(source, { cut = false } = {}) {
  const text = source.charCodeAt(0) === 0xfeff ? source.slice(1) : source;
  const lines = text.split(/\r\n|\n|\r/);
  const items = [];
  for (let index = 0; index < lines.length; index++) {
    const line = lines[index];
    if (!line.trim()) continue;
    const { value, error } = parseJson(line, { cut: false });
    if (error) {
      if (cut && index === lines.length - 1) break;
      return { value: undefined, error: { line: index + 1, column: error.column } };
    }
    items.push(value);
  }
  return { value: { type: "array", items }, error: undefined };
}
