import { useEffect, useRef } from "react";
import { t } from "../i18n";

/** Inline rename input. Press Enter or click outside to save; Esc to cancel. */
/** `step`: Tab to the next item (1) or previous item (-1). */
export function RenameBox({ name, folder, onDone }: { name: string; folder: boolean; onDone(name: string | null, step?: number): void }) {
  const input = useRef<HTMLInputElement>(null);
  const settled = useRef(false);
  const settle = (next: string | null, step?: number) => {
    if (settled.current) return;
    settled.current = true;
    onDone(next === name ? null : next, step);
  };
  useEffect(() => {
    const dot = name.lastIndexOf(".");
    input.current!.focus();
    input.current!.setSelectionRange(0, !folder && dot > 0 ? dot : name.length);
  }, []);
  // Clicking inside the input must not trigger a row click, double-click, or drag.
  const own = (e: React.SyntheticEvent) => e.stopPropagation();
  return (
    <input
      ref={input}
      className="rename"
      aria-label={t("Tên mới")}
      defaultValue={name}
      spellCheck={false}
      onClick={own}
      onDoubleClick={own}
      onMouseDown={own}
      onContextMenu={own}
      onBlur={(e) => settle(e.target.value)}
      onKeyDown={(e) => {
        if (e.nativeEvent.isComposing) return;
        if (e.key === "Tab") {
          e.preventDefault();
          e.stopPropagation();
          return settle(e.currentTarget.value, e.shiftKey ? -1 : 1);
        }
        if (e.key !== "Enter" && e.key !== "Escape") return;
        e.preventDefault();
        e.stopPropagation();
        settle(e.key === "Enter" ? e.currentTarget.value : null);
      }}
    />
  );
}
