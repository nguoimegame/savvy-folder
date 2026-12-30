import { useState } from "react";
import { t } from "../i18n";
import { understand } from "./natural";

/** Natural query parsed into individual filters; remove unwanted ones before applying. */
export function Understood({ query, onApply }: { query: string; onApply(query: string): void }) {
  const [dropped, setDropped] = useState<string[]>([]);
  const parts = understand(query);
  if (!parts) return null;
  const kept = parts.filter((p) => !dropped.includes(p.term));
  return (
    <div className="understood" role="group" aria-label={t("App hiểu câu này là")}>
      <span className="mute">{t("Hiểu là:")}</span>
      {kept.map((part) => (
        <button key={part.term} type="button" className="secondary" title={t("Bỏ điều kiện này ({0})", part.term)} onClick={() => setDropped((d) => [...d, part.term])}>
          {part.label} ✕
        </button>
      ))}
      <button type="button" className="primary" disabled={!kept.length} onClick={() => onApply(kept.map((p) => p.term).join(" "))}>
        {t("Tìm theo cách hiểu này")}
      </button>
    </div>
  );
}
