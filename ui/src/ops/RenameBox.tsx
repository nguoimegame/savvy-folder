import { useEffect, useRef } from "react";

/** Ô đổi tên ngay trong dòng. Enter hoặc bấm ra ngoài là lưu, Esc là bỏ. */
export function RenameBox({ name, folder, onDone }: { name: string; folder: boolean; onDone(name: string | null): void }) {
  const input = useRef<HTMLInputElement>(null);
  const settled = useRef(false);
  const settle = (next: string | null) => {
    if (settled.current) return;
    settled.current = true;
    onDone(next === name ? null : next);
  };
  useEffect(() => {
    const dot = name.lastIndexOf(".");
    input.current!.focus();
    input.current!.setSelectionRange(0, !folder && dot > 0 ? dot : name.length);
  }, []);
  // Bấm trong ô không được thành bấm, bấm đúp hay kéo dòng.
  const own = (e: React.SyntheticEvent) => e.stopPropagation();
  return (
    <input
      ref={input}
      className="rename"
      aria-label="Tên mới"
      defaultValue={name}
      spellCheck={false}
      onClick={own}
      onDoubleClick={own}
      onMouseDown={own}
      onContextMenu={own}
      onBlur={(e) => settle(e.target.value)}
      onKeyDown={(e) => {
        if (e.nativeEvent.isComposing) return;
        if (e.key !== "Enter" && e.key !== "Escape") return;
        e.preventDefault();
        e.stopPropagation();
        settle(e.key === "Enter" ? e.currentTarget.value : null);
      }}
    />
  );
}
