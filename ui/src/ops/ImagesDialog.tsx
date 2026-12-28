import { useState } from "react";
import { formatCount } from "../listing/format";
import { Dialog } from "./Dialog";

export const IMAGES = ["jpg", "jpeg", "png", "bmp", "gif", "tif", "tiff", "webp", "heic"];

/** Đổi định dạng và thu nhỏ; ảnh gốc giữ nguyên. */
export function ImagesDialog({ count, onApply, onClose }: { count: number; onApply(format: string, maxSide: number): void; onClose(): void }) {
  const [format, setFormat] = useState("jpg");
  const [side, setSide] = useState(0);
  return (
    <Dialog
      label="Đổi định dạng và cỡ ảnh"
      title={`Đổi ${formatCount(count)} ảnh`}
      onClose={onClose}
      onSubmit={() => onApply(format, side)}
      actions={
        <button type="submit" className="primary">
          Tạo ảnh
        </button>
      }
    >
      <div className="fields">
        <label>
          Định dạng
          <select autoFocus value={format} onChange={(e) => setFormat(e.target.value)}>
            <option value="jpg">JPG</option>
            <option value="png">PNG</option>
            <option value="bmp">BMP</option>
          </select>
        </label>
        <label>
          Cạnh dài tối đa
          <select value={side} onChange={(e) => setSide(Number(e.target.value))}>
            <option value={0}>Giữ cỡ</option>
            {[3840, 2560, 1920, 1280, 800].map((n) => (
              <option key={n} value={n}>
                {n} px
              </option>
            ))}
          </select>
        </label>
      </div>
      <p className="mute">Ảnh mới nằm cạnh ảnh gốc, không ghi đè.</p>
    </Dialog>
  );
}
