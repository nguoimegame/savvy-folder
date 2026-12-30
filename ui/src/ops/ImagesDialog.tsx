import { useState } from "react";
import { t } from "../i18n";
import { formatCount } from "../listing/format";
import { Dialog } from "./Dialog";

export const IMAGES = ["jpg", "jpeg", "png", "bmp", "gif", "tif", "tiff", "webp", "heic"];

/** Convert format and resize; original images are kept unchanged. */
export function ImagesDialog({ count, onApply, onClose }: { count: number; onApply(format: string, maxSide: number): void; onClose(): void }) {
  const [format, setFormat] = useState("jpg");
  const [side, setSide] = useState(0);
  return (
    <Dialog
      label={t("Đổi định dạng và cỡ ảnh")}
      title={t("Đổi {0} ảnh", formatCount(count))}
      onClose={onClose}
      onSubmit={() => onApply(format, side)}
      actions={
        <button type="submit" className="primary">
          {t("Tạo ảnh")}
        </button>
      }
    >
      <div className="fields">
        <label>
          {t("Định dạng")}
          <select autoFocus value={format} onChange={(e) => setFormat(e.target.value)}>
            <option value="jpg">JPG</option>
            <option value="png">PNG</option>
            <option value="bmp">BMP</option>
          </select>
        </label>
        <label>
          {t("Cạnh dài tối đa")}
          <select value={side} onChange={(e) => setSide(Number(e.target.value))}>
            <option value={0}>{t("Giữ cỡ")}</option>
            {[3840, 2560, 1920, 1280, 800].map((n) => (
              <option key={n} value={n}>
                {n} px
              </option>
            ))}
          </select>
        </label>
      </div>
      <p className="mute">{t("Ảnh mới nằm cạnh ảnh gốc, không ghi đè.")}</p>
    </Dialog>
  );
}
