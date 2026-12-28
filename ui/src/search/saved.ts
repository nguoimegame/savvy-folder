/** Câu tìm gần đây và câu tìm đã lưu, nhớ trong máy. */
export interface Searches {
  recent: string[];
  saved: string[];
}

const KEY = "sfe.searches";
const RECENT = 8;

export function loadSearches(): Searches {
  try {
    const raw = JSON.parse(localStorage.getItem(KEY) ?? "{}") as Partial<Searches>;
    const texts = (list: unknown) => (Array.isArray(list) ? list.filter((q): q is string => typeof q === "string") : []);
    return { recent: texts(raw.recent), saved: texts(raw.saved) };
  } catch {
    return { recent: [], saved: [] };
  }
}

function keep(next: Searches): Searches {
  try {
    localStorage.setItem(KEY, JSON.stringify(next));
  } catch {
    // Hết chỗ lưu thì chỉ mất lịch sử.
  }
  return next;
}

export function remembered(all: Searches, query: string): Searches {
  return keep({ ...all, recent: [query, ...all.recent.filter((q) => q !== query)].slice(0, RECENT) });
}

/** Lưu, hoặc bỏ lưu nếu đã lưu rồi. */
export function toggled(all: Searches, query: string): Searches {
  const saved = all.saved.includes(query) ? all.saved.filter((q) => q !== query) : [...all.saved, query];
  return keep({ ...all, saved });
}
