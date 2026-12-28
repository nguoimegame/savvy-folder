import { useEffect, useRef } from "react";

/** Hỏi trước một việc không lấy lại được. Con trỏ nằm ở Hủy, nên Enter không làm gì mất. */
export function ConfirmDialog({ title, text, action, onConfirm, onClose }: { title: string; text: string; action: string; onConfirm(): void; onClose(): void }) {
  const cancel = useRef<HTMLButtonElement>(null);
  useEffect(() => cancel.current?.focus(), []);
  return (
    <div className="confirm" onKeyDown={(e) => e.key === "Escape" && (e.stopPropagation(), onClose())}>
      <div role="dialog" aria-modal="true" aria-label={title}>
        <h2>{title}</h2>
        <p>{text}</p>
        <div className="confirm-actions">
          <button type="button" className="danger" onClick={onConfirm}>
            {action}
          </button>
          <button type="button" className="secondary" ref={cancel} onClick={onClose}>
            Hủy
          </button>
        </div>
      </div>
    </div>
  );
}
