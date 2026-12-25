import type { IconName } from "../Icon";
import type { Row } from "../ipc";

const GROUPS: [IconName, string, string][] = [
  // [icon, tên loại đứng trước đuôi, các đuôi]
  ["image", "Ảnh", "png jpg jpeg gif webp bmp svg ico heic tif tiff"],
  ["video", "Video", "mp4 mkv avi mov wmv webm"],
  ["audio", "Âm thanh", "mp3 wav flac m4a aac ogg"],
  ["archive", "File nén", "zip rar 7z tar gz"],
  ["doc", "Tài liệu", "doc docx odt rtf ppt pptx pdf txt md"],
  ["sheet", "Bảng tính", "xls xlsx ods csv"],
  ["app", "Chương trình", "exe msi bat cmd ps1 lnk"],
  ["code", "Mã nguồn", "js ts tsx jsx json html css rs py java c cpp h cs go toml yaml yml xml sh"],
];
const NAMED: Record<string, string> = {
  doc: "Tài liệu Word",
  docx: "Tài liệu Word",
  xls: "Bảng tính Excel",
  xlsx: "Bảng tính Excel",
  ppt: "Trình chiếu PowerPoint",
  pptx: "Trình chiếu PowerPoint",
  pdf: "Tài liệu PDF",
  txt: "Văn bản",
  md: "Markdown",
  exe: "Ứng dụng",
  msi: "Bộ cài đặt",
  lnk: "Lối tắt",
};
const byExt = new Map(GROUPS.flatMap(([icon, label, list]) => list.split(" ").map((ext) => [ext, { icon, label }] as const)));

export const iconOf = (row: Pick<Row, "kind" | "ext">): IconName => (row.kind === "folder" ? "folder" : (byExt.get(row.ext)?.icon ?? "file"));

export function typeName(row: Pick<Row, "kind" | "ext">): string {
  if (row.kind === "folder") return "Thư mục";
  if (!row.ext) return "File";
  const upper = row.ext.toUpperCase();
  return NAMED[row.ext] ?? `${byExt.get(row.ext)?.label ?? "File"} ${upper}`;
}
