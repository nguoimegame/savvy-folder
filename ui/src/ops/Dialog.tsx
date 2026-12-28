import type { ReactNode } from "react";
import { t, tm } from "../i18n";

/** Khung chung của các hộp thoại lớn: tiêu đề, nội dung, hàng nút. Có `onSubmit` thì là một form. */
export function Dialog({ label, title = label, close = t("Hủy"), actions, onClose, onSubmit, children }: {
  /** Tên cho trình đọc màn hình. */
  label: string;
  title?: string;
  /** Chữ trên nút đóng. */
  close?: string;
  /** Các nút sau nút đóng. */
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
        {/* Form thì con trỏ đứng ở ô nhập đầu tiên. */}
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

/** Dòng báo đang chờ, hoặc lỗi, của một lần `useLoaded`. */
export function Pending({ of, text }: { of: { value?: unknown; error: string }; text: string }) {
  if (of.error) return <p role="alert">{tm(of.error)}</p>;
  return of.value === undefined ? <p className="mute">{text}</p> : null;
}
