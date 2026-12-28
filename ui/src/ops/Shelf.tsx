import { t } from "../i18n";
import { readStored, texts, writeStored } from "../lib/store";
import { nameOf } from "../nav/path";

const KEY = "sfe.shelf";

/** Giá tạm nhớ qua lần mở sau. */
export const loadShelf = (): string[] => texts(readStored(KEY));
export const saveShelf = (paths: string[]) => writeStored(KEY, paths);

/** Thanh giá tạm ở cuối cửa sổ: các mục gom từ nhiều nơi. */
export function Shelf({ paths, canDrop, onDrop, onRemove, onClear }: {
  paths: string[];
  canDrop: boolean;
  onDrop(effect: "copy" | "move"): void;
  onRemove(path: string): void;
  onClear(): void;
}) {
  return (
    <section className="shelf" aria-label={t("Giá tạm")}>
      <strong>{t("Giá tạm ({0})", paths.length)}</strong>
      <ul>
        {paths.map((path) => (
          <li key={path} title={path}>
            {nameOf(path) || path}
            <button type="button" aria-label={t("Bỏ {0} khỏi giá", path)} onClick={() => onRemove(path)}>
              ✕
            </button>
          </li>
        ))}
      </ul>
      <button type="button" className="secondary" disabled={!canDrop} onClick={() => onDrop("copy")}>
        {t("Chép vào đây")}
      </button>
      <button type="button" className="secondary" disabled={!canDrop} onClick={() => onDrop("move")}>
        {t("Chuyển vào đây")}
      </button>
      <button type="button" className="secondary" onClick={onClear}>
        {t("Bỏ hết")}
      </button>
    </section>
  );
}
