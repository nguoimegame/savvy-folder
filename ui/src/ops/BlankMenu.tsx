import { useEffect, useRef } from "react";
import type { FileOps } from "./useFileOps";

/** Menu khi bấm phải vào vùng trống của danh sách: các lệnh không cần chọn gì. */
export function BlankMenu({ at, ops, onClose }: { at: { x: number; y: number }; ops: FileOps; onClose(): void }) {
  const menu = useRef<HTMLDivElement>(null);
  useEffect(() => {
    menu.current?.focus();
    const outside = (e: Event) => !menu.current?.contains(e.target as Node) && onClose();
    window.addEventListener("mousedown", outside, true);
    window.addEventListener("blur", onClose);
    return () => {
      window.removeEventListener("mousedown", outside, true);
      window.removeEventListener("blur", onClose);
    };
  }, [onClose]);
  const item = (label: string, run: () => void) => (
    <button
      type="button"
      role="menuitem"
      disabled={!ops.can.paste}
      onClick={() => {
        onClose();
        run();
      }}
    >
      {label}
    </button>
  );
  return (
    <div
      ref={menu}
      className="popup"
      role="menu"
      tabIndex={-1}
      style={{ left: at.x, top: at.y }}
      onKeyDown={(e) => {
        if (e.key !== "Escape") return;
        e.preventDefault();
        e.stopPropagation();
        onClose();
      }}
    >
      {item("Dán", () => ops.paste())}
      {item("Thư mục mới", () => ops.create(true))}
      {item("Tệp văn bản mới", () => ops.create(false))}
    </div>
  );
}
