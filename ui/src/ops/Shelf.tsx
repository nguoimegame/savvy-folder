const KEY = "sfe.shelf";

/** Giá tạm nhớ qua lần mở sau. */
export function loadShelf(): string[] {
  try {
    const read: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(read) ? read.filter((p): p is string => typeof p === "string") : [];
  } catch {
    return [];
  }
}

export function saveShelf(paths: string[]) {
  try {
    localStorage.setItem(KEY, JSON.stringify(paths));
  } catch {
    // đầy hoặc bị chặn: giá chỉ sống tới khi đóng app
  }
}

/** Thanh giá tạm ở cuối cửa sổ: các mục gom từ nhiều nơi. */
export function Shelf({ paths, canDrop, onDrop, onRemove, onClear }: {
  paths: string[];
  canDrop: boolean;
  onDrop(effect: "copy" | "move"): void;
  onRemove(path: string): void;
  onClear(): void;
}) {
  return (
    <section className="shelf" aria-label="Giá tạm">
      <strong>Giá tạm ({paths.length})</strong>
      <ul>
        {paths.map((path) => (
          <li key={path} title={path}>
            {path.slice(path.lastIndexOf("\\") + 1) || path}
            <button type="button" aria-label={`Bỏ ${path} khỏi giá`} onClick={() => onRemove(path)}>
              ✕
            </button>
          </li>
        ))}
      </ul>
      <button type="button" className="secondary" disabled={!canDrop} onClick={() => onDrop("copy")}>
        Chép vào đây
      </button>
      <button type="button" className="secondary" disabled={!canDrop} onClick={() => onDrop("move")}>
        Chuyển vào đây
      </button>
      <button type="button" className="secondary" onClick={onClear}>
        Bỏ hết
      </button>
    </section>
  );
}
