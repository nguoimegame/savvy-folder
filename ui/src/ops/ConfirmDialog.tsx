import { type KeyboardEvent, type MouseEvent, useEffect, useRef } from "react";
import { t } from "../i18n";

/** Trap keyboard input and focus inside the dialog. */
const modal = (onClose: () => void) => ({
  className: "confirm",
  onKeyDown(e: KeyboardEvent<HTMLElement>) {
    // Prevent the list or Space map behind it from receiving events.
    e.stopPropagation();
    if (e.key === "Escape") return onClose();
    if (e.key !== "Tab") return;
    const stops = [...e.currentTarget.querySelectorAll<HTMLElement>("input, button")];
    const next = stops.indexOf(document.activeElement as HTMLElement) + (e.shiftKey ? -1 : 1);
    e.preventDefault();
    stops[(next + stops.length) % stops.length].focus();
  },
  // Clicking a non-focusable area would move focus outside the dialog.
  onMouseDown(e: MouseEvent) {
    if (!(e.target as HTMLElement).closest("input, button")) e.preventDefault();
  },
});

/** Confirm an irreversible action. Focus starts on Cancel so pressing Enter cannot lose data. */
export function ConfirmDialog({ title, text, items, action, onConfirm, onClose }: { title: string; text: string; /** Names of what the action touches. */ items?: string[]; action: string; onConfirm(): void; onClose(): void }) {
  const cancel = useRef<HTMLButtonElement>(null);
  useEffect(() => cancel.current?.focus(), []);
  return (
    <div {...modal(onClose)}>
      <div role="dialog" aria-modal="true" aria-label={title}>
        <h2>{title}</h2>
        <p>{text}</p>
        {items && <pre className="confirm-items">{items.join("\n")}</pre>}
        <div className="confirm-actions">
          <button type="button" className="danger" onClick={onConfirm}>
            {action}
          </button>
          <button type="button" className="secondary" ref={cancel} onClick={onClose}>
            {t("Hủy")}
          </button>
        </div>
      </div>
    </div>
  );
}

/** Prompt for a name. */
export function PromptDialog({ title, value, label = t("Tên mới"), action = t("Đổi tên"), secret, onDone, onClose }: {
  title: string;
  value: string;
  label?: string;
  action?: string;
  secret?: boolean;
  onDone(value: string): void;
  onClose(): void;
}) {
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => input.current?.select(), []);
  return (
    <div {...modal(onClose)}>
      <form
        role="dialog"
        aria-modal="true"
        aria-label={title}
        onSubmit={(e) => {
          e.preventDefault();
          const next = input.current!.value;
          if (next === value) onClose();
          else onDone(next);
        }}
      >
        <h2>{title}</h2>
        <input ref={input} aria-label={label} type={secret ? "password" : "text"} defaultValue={value} spellCheck={false} autoFocus />
        <div className="confirm-actions">
          <button type="submit" className="secondary">
            {action}
          </button>
          <button type="button" className="secondary" onClick={onClose}>
            {t("Hủy")}
          </button>
        </div>
      </form>
    </div>
  );
}
