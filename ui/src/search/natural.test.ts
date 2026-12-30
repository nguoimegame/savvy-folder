import { expect, it } from "vitest";
import { understand } from "./natural";

/** Wednesday, 2026-04-15, local time. */
const NOW = new Date(2026, 3, 15, 10, 30);

const terms = (sentence: string, now = NOW) => understand(sentence, now)?.map((p) => p.term) ?? null;

it("trả null khi chỉ là tên file thường, chuỗi rỗng hoặc đã dùng cú pháp tìm", () => {
  expect(understand("", NOW)).toBeNull();
  expect(understand("   ", NOW)).toBeNull();
  expect(understand("báo cáo tài chính quý 1", NOW)).toBeNull();
  expect(understand("tìm các file của tôi", NOW)).toBeNull();
  expect(understand("ext:pdf báo cáo", NOW)).toBeNull();
  expect(understand("size:>10mb", NOW)).toBeNull();
  expect(understand("*.jpg", NOW)).toBeNull();
  expect(understand("ảnh | video", NOW)).toBeNull();
  expect(understand("!nháp báo cáo", NOW)).toBeNull();
});

it("nhận diện đủ các loại file và thư mục, tiếng Việt có dấu, không dấu và tiếng Anh", () => {
  expect(terms("ảnh")).toEqual(["ext:jpg;jpeg;png;gif;webp;bmp;svg;heic;tif;tiff"]);
  expect(terms("hình ảnh")).toEqual(["ext:jpg;jpeg;png;gif;webp;bmp;svg;heic;tif;tiff"]);
  expect(terms("hinh")).toEqual(["ext:jpg;jpeg;png;gif;webp;bmp;svg;heic;tif;tiff"]);
  expect(terms("photo")).toEqual(["ext:jpg;jpeg;png;gif;webp;bmp;svg;heic;tif;tiff"]);
  expect(terms("images")).toEqual(["ext:jpg;jpeg;png;gif;webp;bmp;svg;heic;tif;tiff"]);

  expect(terms("video")).toEqual(["ext:mp4;mkv;avi;mov;wmv;webm;m4v;flv"]);
  expect(terms("phim")).toEqual(["ext:mp4;mkv;avi;mov;wmv;webm;m4v;flv"]);

  expect(terms("nhạc")).toEqual(["ext:mp3;wav;flac;m4a;aac;ogg;wma"]);
  expect(terms("am thanh")).toEqual(["ext:mp3;wav;flac;m4a;aac;ogg;wma"]);
  expect(terms("music")).toEqual(["ext:mp3;wav;flac;m4a;aac;ogg;wma"]);

  expect(terms("tài liệu")).toEqual(["ext:pdf;doc;docx;xls;xlsx;ppt;pptx;txt;rtf;odt;ods;odp;md"]);
  expect(terms("tai lieu")).toEqual(["ext:pdf;doc;docx;xls;xlsx;ppt;pptx;txt;rtf;odt;ods;odp;md"]);
  expect(terms("documents")).toEqual(["ext:pdf;doc;docx;xls;xlsx;ppt;pptx;txt;rtf;odt;ods;odp;md"]);

  expect(terms("pdf")).toEqual(["ext:pdf"]);
  expect(terms("word")).toEqual(["ext:doc;docx"]);
  expect(terms("excel")).toEqual(["ext:xls;xlsx;xlsm;csv;ods"]);
  expect(terms("bang tinh")).toEqual(["ext:xls;xlsx;xlsm;csv;ods"]);
  expect(terms("powerpoint")).toEqual(["ext:ppt;pptx;odp"]);
  expect(terms("slide")).toEqual(["ext:ppt;pptx;odp"]);
  expect(terms("file nén")).toEqual(["ext:zip;rar;7z;tar;gz;tgz;bz2;xz;zst"]);
  expect(terms("zip")).toEqual(["ext:zip;rar;7z;tar;gz;tgz;bz2;xz;zst"]);
  expect(terms("bộ cài")).toEqual(["ext:exe;msi;msix"]);
  expect(terms("installer")).toEqual(["ext:exe;msi;msix"]);
  expect(terms("thư mục")).toEqual(["folder:"]);
  expect(terms("folder")).toEqual(["folder:"]);
});

it("không khớp từ loại file nằm bên trong từ dài hơn hoặc từ tiếng Việt khác dấu", () => {
  expect(understand("cảnh đẹp", NOW)).toBeNull();
  expect(understand("password manager", NOW)).toBeNull();
  expect(understand("zipper", NOW)).toBeNull();
  expect(understand("ánh sáng", NOW)).toBeNull();
  expect(understand("ảnh thẻ cảnh đẹp", NOW)).toEqual([
    { term: "ext:jpg;jpeg;png;gif;webp;bmp;svg;heic;tif;tiff", label: "ảnh" },
    { term: "thẻ", label: "tên có “thẻ”" },
    { term: "cảnh", label: "tên có “cảnh”" },
    { term: "đẹp", label: "tên có “đẹp”" },
  ]);
  expect(understand("ảnh nền Mỹ máy tính", NOW)).toEqual([
    { term: "ext:jpg;jpeg;png;gif;webp;bmp;svg;heic;tif;tiff", label: "ảnh" },
    { term: "nền", label: "tên có “nền”" },
    { term: "Mỹ", label: "tên có “Mỹ”" },
    { term: "máy", label: "tên có “máy”" },
    { term: "tính", label: "tên có “tính”" },
  ]);
});

it("hiểu các mốc thời gian hôm nay, hôm qua, tuần, tháng, năm theo lịch địa phương", () => {
  expect(understand("ảnh hôm nay", NOW)).toEqual([
    { term: "ext:jpg;jpeg;png;gif;webp;bmp;svg;heic;tif;tiff", label: "ảnh" },
    { term: "dm:today", label: "sửa hôm nay" },
  ]);
  expect(terms("video hom qua")).toEqual(["ext:mp4;mkv;avi;mov;wmv;webm;m4v;flv", "dm:yesterday"]);
  expect(terms("today photos")).toEqual(["dm:today", "ext:jpg;jpeg;png;gif;webp;bmp;svg;heic;tif;tiff"]);
  expect(terms("yesterday pdf")).toEqual(["dm:yesterday", "ext:pdf"]);

  // Wednesday 2026-04-15: this week is 13..19, last week is 06..12 (Monday start).
  expect(terms("pdf tuần này")).toEqual(["ext:pdf", "dm:2026-04-13..2026-04-19"]);
  expect(terms("pdf this week")).toEqual(["ext:pdf", "dm:2026-04-13..2026-04-19"]);
  expect(terms("pdf tuan truoc")).toEqual(["ext:pdf", "dm:2026-04-06..2026-04-12"]);
  expect(terms("pdf last week")).toEqual(["ext:pdf", "dm:2026-04-06..2026-04-12"]);

  expect(terms("pdf tháng này")).toEqual(["ext:pdf", "dm:2026-04-01..2026-04-30"]);
  expect(terms("pdf this month")).toEqual(["ext:pdf", "dm:2026-04-01..2026-04-30"]);
  expect(terms("pdf tháng trước")).toEqual(["ext:pdf", "dm:2026-03-01..2026-03-31"]);
  expect(terms("pdf last month")).toEqual(["ext:pdf", "dm:2026-03-01..2026-03-31"]);

  expect(terms("pdf năm nay")).toEqual(["ext:pdf", "dm:2026"]);
  expect(terms("pdf this year")).toEqual(["ext:pdf", "dm:2026"]);
  expect(terms("pdf năm ngoái")).toEqual(["ext:pdf", "dm:2025"]);
  expect(terms("pdf last year")).toEqual(["ext:pdf", "dm:2025"]);
});

it("tính đúng biên tuần Chủ nhật, chuyển năm và tháng Hai năm nhuận", () => {
  // Sunday 2026-04-19 still belongs to the week starting Monday 2026-04-13.
  const sunday = new Date(2026, 3, 19, 22, 0);
  expect(terms("tuần này", sunday)).toEqual(["dm:2026-04-13..2026-04-19"]);
  expect(terms("tuần trước", sunday)).toEqual(["dm:2026-04-06..2026-04-12"]);

  // Thursday 2026-01-01: this week starts on 2025-12-29, last month is 2025-12.
  const newYear = new Date(2026, 0, 1, 9, 0);
  expect(terms("tuần này", newYear)).toEqual(["dm:2025-12-29..2026-01-04"]);
  expect(terms("tháng trước", newYear)).toEqual(["dm:2025-12-01..2025-12-31"]);

  // March 2024 (leap year): the previous month has 29 days; day 31 must not overflow the month.
  const leapMarch = new Date(2024, 2, 31, 8, 0);
  expect(terms("tháng trước", leapMarch)).toEqual(["dm:2024-02-01..2024-02-29"]);
});

it("hiểu thời gian tương đối: N ngày/tuần/tháng qua và cũ hơn N ngày/tháng/năm", () => {
  expect(understand("tài liệu 7 ngày qua", NOW)).toEqual([
    { term: "ext:pdf;doc;docx;xls;xlsx;ppt;pptx;txt;rtf;odt;ods;odp;md", label: "tài liệu" },
    { term: "dm:7days", label: "sửa trong 7 ngày qua" },
  ]);
  expect(terms("ảnh trong 2 tuần gần đây")).toEqual(["ext:jpg;jpeg;png;gif;webp;bmp;svg;heic;tif;tiff", "dm:2weeks"]);
  expect(terms("video 3 thang qua")).toEqual(["ext:mp4;mkv;avi;mov;wmv;webm;m4v;flv", "dm:3months"]);
  expect(terms("files modified in the last 14 days")).toEqual(["dm:14days"]);
  expect(terms("photos past 1 month")).toEqual(["ext:jpg;jpeg;png;gif;webp;bmp;svg;heic;tif;tiff", "dm:1month"]);
  expect(terms("pdf within 5 days")).toEqual(["ext:pdf", "dm:5days"]);

  expect(understand("file cũ hơn 6 tháng", NOW)).toEqual([{ term: "dm:>6months", label: "cũ hơn 6 tháng" }]);
  expect(terms("cu hon 30 ngay")).toEqual(["dm:>30days"]);
  expect(terms("cũ hơn 1 năm")).toEqual(["dm:>1year"]);
  expect(terms("older than 7 days")).toEqual(["dm:>7days"]);
  expect(terms("files older than a year")).toEqual(["dm:>1year"]);
  expect(terms("videos more than 2 years ago")).toEqual(["ext:mp4;mkv;avi;mov;wmv;webm;m4v;flv", "dm:>2years"]);
});

it("hiểu tháng cụ thể và năm cụ thể bằng tiếng Việt và tiếng Anh", () => {
  expect(understand("hóa đơn tháng 3", NOW)).toEqual([
    { term: "dm:2026-03-01..2026-03-31", label: "sửa tháng 3/2026" },
    { term: "hóa", label: "tên có “hóa”" },
    { term: "đơn", label: "tên có “đơn”" },
  ]);
  // November has not arrived yet in 2026, so resolve to November 2025.
  expect(terms("tháng 11")).toEqual(["dm:2025-11-01..2025-11-30"]);
  expect(terms("tháng 3 năm 2025")).toEqual(["dm:2025-03-01..2025-03-31"]);
  expect(terms("tháng 2/2024")).toEqual(["dm:2024-02-01..2024-02-29"]);
  expect(terms("photos in March")).toEqual(["ext:jpg;jpeg;png;gif;webp;bmp;svg;heic;tif;tiff", "dm:2026-03-01..2026-03-31"]);
  expect(terms("photos in May 2025")).toEqual(["ext:jpg;jpeg;png;gif;webp;bmp;svg;heic;tif;tiff", "dm:2025-05-01..2025-05-31"]);

  expect(understand("tài liệu năm 2025", NOW)).toEqual([
    { term: "ext:pdf;doc;docx;xls;xlsx;ppt;pptx;txt;rtf;odt;ods;odp;md", label: "tài liệu" },
    { term: "dm:2025", label: "sửa năm 2025" },
  ]);
  expect(terms("documents from 2024")).toEqual(["ext:pdf;doc;docx;xls;xlsx;ppt;pptx;txt;rtf;odt;ods;odp;md", "dm:2024"]);
});

it("hiểu điều kiện dung lượng và lối tắt file lớn / large", () => {
  expect(understand("video lớn hơn 10 MB", NOW)).toEqual([
    { term: "ext:mp4;mkv;avi;mov;wmv;webm;m4v;flv", label: "video" },
    { term: "size:>10mb", label: "lớn hơn 10 MB" },
  ]);
  expect(terms("ảnh trên 1,5 GB")).toEqual(["ext:jpg;jpeg;png;gif;webp;bmp;svg;heic;tif;tiff", "size:>1.5gb"]);
  expect(terms("tài liệu nhỏ hơn 500kb")).toEqual(["ext:pdf;doc;docx;xls;xlsx;ppt;pptx;txt;rtf;odt;ods;odp;md", "size:<500kb"]);
  expect(terms("pdf dưới 2 MB")).toEqual(["ext:pdf", "size:<2mb"]);
  expect(terms("files bigger than 50mb")).toEqual(["size:>50mb"]);
  expect(terms("images over 5 MB")).toEqual(["ext:jpg;jpeg;png;gif;webp;bmp;svg;heic;tif;tiff", "size:>5mb"]);
  expect(terms("files smaller than 200kb")).toEqual(["size:<200kb"]);
  expect(terms("docs under 1gb")).toEqual(["ext:pdf;doc;docx;xls;xlsx;ppt;pptx;txt;rtf;odt;ods;odp;md", "size:<1gb"]);
  expect(terms("video từ 10mb đến 50mb")).toEqual(["ext:mp4;mkv;avi;mov;wmv;webm;m4v;flv", "size:10mb..50mb"]);

  expect(understand("tìm file lớn", NOW)).toEqual([{ term: "size:>100mb", label: "lớn hơn 100 MB" }]);
  expect(terms("find all large files")).toEqual(["size:>100mb"]);
  // "file lớn hơn 20mb" must parse as >20mb rather than being matched early by "file lớn".
  expect(terms("file lớn hơn 20mb")).toEqual(["size:>20mb"]);
});

it("lược từ đệm, giữ nguyên dấu tiếng Việt ở phần tên và gộp loại file hẹp hơn", () => {
  expect(understand("tìm các file ảnh du lịch Đà Lạt của tôi được sửa từ tuần trước lớn hơn 5mb", NOW)).toEqual([
    { term: "ext:jpg;jpeg;png;gif;webp;bmp;svg;heic;tif;tiff", label: "ảnh" },
    { term: "dm:2026-04-06..2026-04-12", label: "sửa tuần trước" },
    { term: "size:>5mb", label: "lớn hơn 5 MB" },
    { term: "du", label: "tên có “du”" },
    { term: "lịch", label: "tên có “lịch”" },
    { term: "Đà", label: "tên có “Đà”" },
    { term: "Lạt", label: "tên có “Lạt”" },
  ]);

  // "tài liệu pdf" collapses to ext:pdf instead of repeating two ext: filters.
  expect(understand("tìm tài liệu pdf Hợp đồng 2025", NOW)).toEqual([
    { term: "ext:pdf", label: "file PDF" },
    { term: "Hợp", label: "tên có “Hợp”" },
    { term: "đồng", label: "tên có “đồng”" },
    { term: "2025", label: "tên có “2025”" },
  ]);

  expect(understand("find all my excel reports from last month", NOW)).toEqual([
    { term: "ext:xls;xlsx;xlsm;csv;ods", label: "bảng tính" },
    { term: "dm:2026-03-01..2026-03-31", label: "sửa tháng trước" },
    { term: "reports", label: "tên có “reports”" },
  ]);

  // Uppercase, surrounding punctuation, comparison operators, and the Vietnamese word "in" are not dropped.
  expect(understand("ẢNH, lớn hơn 10 MB.")).toEqual([
    { term: "ext:jpg;jpeg;png;gif;webp;bmp;svg;heic;tif;tiff", label: "ảnh" },
    { term: "size:>10mb", label: "lớn hơn 10 MB" },
  ]);
  expect(terms("tài liệu máy in < 500kb")).toEqual([
    "ext:pdf;doc;docx;xls;xlsx;ppt;pptx;txt;rtf;odt;ods;odp;md",
    "size:<500kb",
    "máy",
    "in",
  ]);
});
