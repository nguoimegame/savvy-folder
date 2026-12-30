import { msg, t } from "../i18n";
import type { IconName } from "../Icon";
import type { Row } from "../ipc";

const GROUPS: [IconName, string, string][] = [
  // [icon, type label prefix before extension, extensions]
  ["image", msg("Ảnh {0}"), "png jpg jpeg gif webp bmp svg ico heic tif tiff"],
  ["video", msg("Video {0}"), "mp4 mkv avi mov wmv webm"],
  ["audio", msg("Âm thanh {0}"), "mp3 wav flac m4a aac ogg"],
  ["archive", msg("File nén {0}"), "zip rar 7z tar gz"],
  ["doc", msg("Tài liệu {0}"), "doc docx odt rtf ppt pptx pdf txt md"],
  ["sheet", msg("Bảng tính {0}"), "xls xlsx ods csv"],
  ["app", msg("Chương trình {0}"), "exe msi bat cmd ps1 lnk"],
  ["code", msg("Mã nguồn {0}"), "js ts tsx jsx json html css rs py java c cpp h cs go toml yaml yml xml sh"],
];
const NAMED: Record<string, string> = {
  doc: msg("Tài liệu Word"),
  docx: msg("Tài liệu Word"),
  xls: msg("Bảng tính Excel"),
  xlsx: msg("Bảng tính Excel"),
  ppt: msg("Trình chiếu PowerPoint"),
  pptx: msg("Trình chiếu PowerPoint"),
  pdf: msg("Tài liệu PDF"),
  txt: msg("Văn bản"),
  md: msg("Markdown"),
  exe: msg("Ứng dụng"),
  msi: msg("Bộ cài đặt"),
  lnk: msg("Lối tắt"),
};
const byExt = new Map(GROUPS.flatMap(([icon, label, list]) => list.split(" ").map((ext) => [ext, { icon, label }] as const)));

/** Extensions belonging to the file type drawn with this icon. */
export const extsOf = (icon: IconName): string[] => GROUPS.find((group) => group[0] === icon)?.[2].split(" ") ?? [];

export const iconOf = (row: Pick<Row, "kind" | "ext">): IconName => (row.kind === "folder" ? "folder" : (byExt.get(row.ext)?.icon ?? "file"));

export function typeName(row: Pick<Row, "kind" | "ext">): string {
  if (row.kind === "folder") return t("Thư mục");
  if (!row.ext) return t("File");
  const upper = row.ext.toUpperCase();
  const named = NAMED[row.ext];
  if (named) return t(named);
  const pattern = byExt.get(row.ext)?.label;
  return pattern ? t(pattern, upper) : t("File {0}", upper);
}
