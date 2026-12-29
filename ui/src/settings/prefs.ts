/** Lựa chọn hiển thị chỉ giao diện dùng, nhớ qua lần mở sau. */
import { readStored, writeStored } from "../lib/store";
import { type Column, readColumns } from "../listing/columns";
import { type MenuCommand, readHidden } from "../menu/commands";

const KEY = "sfe.prefs";

export interface Prefs {
  hideExt: boolean;
  showSystem: boolean;
  checkboxes: boolean;
  /** Tính và hiện dung lượng thư mục trong danh sách. */
  folderSizes?: boolean;
  /** Phím tắt người dùng đặt lại, theo mã lệnh. */
  keys?: Partial<Record<string, string>>;
  /** Chấm trạng thái Git trong danh sách. */
  git?: boolean;
  /** Kiểu xem cột lồng nhau. */
  miller?: boolean;
  /** Hỏi savvyfolder.com mỗi ngày xem có bản mới. App không tự nối mạng, nên phải do người dùng bật. */
  updates?: boolean;
  /** Hiện khung chi tiết. */
  details: boolean;
  detailsWidth: number;
  columns: Column[];
  /** Lệnh bị ẩn khỏi menu chuột phải. */
  menuHidden: MenuCommand[];
}

export function loadPrefs(): Prefs {
  const read = (readStored(KEY) ?? {}) as Partial<Prefs>;
  return {
    hideExt: read.hideExt === true,
    showSystem: read.showSystem === true,
    checkboxes: read.checkboxes === true,
    folderSizes: read.folderSizes === true,
    git: read.git === true,
    miller: read.miller === true,
    updates: read.updates === true,
    keys: Object.fromEntries(Object.entries(read.keys ?? {}).filter(([, key]) => typeof key === "string")),
    columns: readColumns(read.columns),
    menuHidden: readHidden(read.menuHidden),
    details: read.details !== false,
    detailsWidth: typeof read.detailsWidth === "number" && read.detailsWidth >= 220 && read.detailsWidth <= 720 ? read.detailsWidth : 300,
  };
}

export const savePrefs = (prefs: Prefs) => writeStored(KEY, prefs);
