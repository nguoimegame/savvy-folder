import { useState } from "react";
import { t, tm } from "../i18n";
import type { DefaultExplorer } from "./useDefaultExplorer";

const KEY = "sfe.defaultPrompt";
const LATER_MS = 7 * 86_400_000;

/** `never`, hoặc thời điểm được nhắc lại. */
function muted(): boolean {
  try {
    const saved = localStorage.getItem(KEY);
    return saved === "never" || Number(saved) > Date.now();
  } catch {
    return false;
  }
}

function mute(until: string) {
  try {
    localStorage.setItem(KEY, until);
  } catch {
    // đầy hoặc bị chặn: lần mở sau nhắc lại
  }
}

/** Nhắc và hướng dẫn đặt app làm trình duyệt file mặc định, khi nó chưa phải. */
export function DefaultPrompt({ explorer }: { explorer: DefaultExplorer }) {
  const [hidden, setHidden] = useState(muted);
  const [done, setDone] = useState(false);
  if (hidden || (explorer.on !== false && !done)) return null;

  const dismiss = (until: string) => {
    mute(until);
    setHidden(true);
  };
  return (
    <section className="default-prompt" aria-label={t("Đặt làm mặc định")}>
      {done ? (
        <>
          <p role="status">
            <strong>{t("Đã đặt làm mặc định.")}</strong>{" "}
            {t("Nhấn Win E để thử. Muốn trả lại cho File Explorer, vào Cài đặt, mục Hệ thống.")}
          </p>
          <button type="button" className="secondary" aria-label={t("Đóng thông báo")} onClick={() => setHidden(true)}>
            {t("Đóng")}
          </button>
        </>
      ) : (
        <>
          <p>
            <strong>{t("SavvyFolder chưa phải trình duyệt file mặc định.")}</strong>{" "}
            {t("Khi đặt làm mặc định, thư mục, ổ đĩa và Win E sẽ mở bằng app này. Chỉ đổi cho tài khoản Windows của bạn, trả lại được trong Cài đặt.")}
          </p>
          <button type="button" className="primary" disabled={explorer.busy} onClick={() => void explorer.change(true).then(setDone)}>
            {t("Đặt làm mặc định")}
          </button>
          <button type="button" className="secondary" onClick={() => dismiss(String(Date.now() + LATER_MS))}>
            {t("Để sau")}
          </button>
          <button type="button" className="secondary" onClick={() => dismiss("never")}>
            {t("Không nhắc lại")}
          </button>
          {explorer.error && (
            <p role="alert" className="warn">
              {tm(explorer.error)}
            </p>
          )}
        </>
      )}
    </section>
  );
}
