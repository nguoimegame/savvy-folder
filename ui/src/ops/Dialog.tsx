import type { ReactNode } from "react";
import { t, tm } from "../i18n";

/** Shared layout for large dialogs: title, body, button row. Acts as a form when `onSubmit` is set. */
export function Dialog({ label, title = label, close = t("Hủy"), actions, onClose, onSubmit, children }: {
  /** Accessible name for screen readers. */
  label: string;
  title?: string;
  /** Label on the close button. */
  close?: string;
  /** Buttons after the close button. */
  actions: ReactNode;
  onClose(): void;
  onSubmit?(): void;
  children: ReactNode;
}) {
  const inside = (
    <>
      <h2>{title}</h2>
      {children}
      <div className="confirm-actions">
        {/* In a form, focus starts on the first input. */}
        <button type="button" className="secondary" autoFocus={!onSubmit} onClick={onClose}>
          {close}
        </button>
        {actions}
      </div>
    </>
  );
  const frame = { role: "dialog", "aria-label": label, onKeyDown: (e: { key: string }) => e.key === "Escape" && onClose() };
  return (
    <div className="confirm rename-many">
      {onSubmit ? (
        <form
          {...frame}
          onSubmit={(e) => {
            e.preventDefault();
            onSubmit();
          }}
        >
          {inside}
        </form>
      ) : (
        <div {...frame} tabIndex={-1}>
          {inside}
        </div>
      )}
    </div>
  );
}

/** Loading or error status line for a `useLoaded` call. */
export function Pending({ of, text }: { of: { value?: unknown; error: string }; text: string }) {
  if (of.error) return <p role="alert">{tm(of.error)}</p>;
  return of.value === undefined ? <p className="mute">{text}</p> : null;
}
