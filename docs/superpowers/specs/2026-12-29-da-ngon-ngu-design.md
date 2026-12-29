# Giao diện theo mọi ngôn ngữ của Windows (SYS-15)

Ngày 29/12/2026. Người dùng yêu cầu: "Thêm tính năng đa ngôn ngữ. Support tất cả các ngôn ngữ của Windows". Các lựa chọn dưới đây do Claude chọn, theo lời dặn tự quyết thiết kế.

**Mục tiêu:** ai đang dùng Windows 11 bằng ngôn ngữ nào thì mở app lên thấy ngôn ngữ đó, không phải tìm chỗ đổi.

**Phạm vi "tất cả":** 88 ngôn ngữ Microsoft liệt kê cho Windows 11 ([danh sách](https://learn.microsoft.com/en-us/windows-hardware/manufacture/desktop/available-language-packs-for-windows?view=windows-11)): 43 gói ngôn ngữ và 45 gói giao diện (LIP). Đã có tiếng Việt và tiếng Anh từ SYS-13.

## Cách tiếp cận

| Cách | Được | Mất |
|---|---|---|
| **Mỗi ngôn ngữ một file JSON, chỉ nạp file đang dùng (chọn)** | Giữ `t()` và khóa tiếng Việt đang có; mở app không chậm đi; người biết tiếng sửa được một file | Thêm nhiều file vào repo |
| Dùng thư viện i18next hay FormatJS | Có sẵn số nhiều | Thêm phụ thuộc, phải viết lại 900 câu |
| Dịch lúc chạy bằng dịch vụ mạng | Không cần file | App cam kết không gửi gì ra mạng |

## Cách làm

| Phần | Cách làm |
|---|---|
| File dịch | `ui/src/i18n/locales/<mã>.json`, khóa là câu tiếng Việt. Thiếu câu nào thì hiện tiếng Anh |
| Biến thể vùng | `fr-CA`, `es-MX`, `ca-valencia`, `sr-Cyrl-BA`, `en-GB` chỉ ghi câu khác với ngôn ngữ gốc |
| Số nhiều | Giá trị có thể là `{ "one": …, "few": …, "other": … }`, chọn bằng `Intl.PluralRules` theo số đầu tiên trong câu |
| Mặc định | "Theo Windows": khớp ngôn ngữ, chữ viết rồi vùng; không khớp thì tiếng Anh |
| Phải sang trái | Ả Rập, Do Thái, Ba Tư, Urdu, Uyghur: `dir="rtl"`; CSS dùng thuộc tính logic; đường dẫn và bản đồ vẫn trái sang phải |
| Ngày, giờ, số | Theo ngôn ngữ đang chọn, chữ số 0-9 |
| Câu của phần Rust | Khóa là câu mẫu suy ra từ `patterns` |
| Trình xem có sẵn | Chữ nằm ở `extensions/_sdk/words/<mã>.js`; `ctx.lang` là mã ngôn ngữ |

## Tiến độ bản dịch

Ngày 29/12/2026 có 40 trên 88 ngôn ngữ. `ui/src/i18n/langs.ts` liệt kê đủ 88; Cài đặt chỉ hiện ngôn ngữ đã có file trong `locales/`, nên thêm file là xong. Ngôn ngữ chưa có thì app dùng ngôn ngữ kế tiếp trong Windows của người dùng, cuối cùng là tiếng Anh.

Còn thiếu:

- Gói ngôn ngữ: `es-MX`, `fr-CA`, `pt-PT`, `ro`, `sk`, `sl`, `sr-Latn`, `sv`, `th`, `tr`, `uk`, `zh-CN`, `zh-TW`.
- LIP: `az`, `be`, `bn`, `bs`, `ca-valencia`, `fa`, `fil`, `ga`, `gd`, `gu`, `hi`, `is`, `ka`, `kk`, `kn`, `kok`, `lb`, `lo`, `mi`, `mk`, `ml`, `mr`, `ms`, `mt`, `ne`, `nn`, `or`, `pa`, `quz`, `sr-Cyrl`, `sr-Cyrl-BA`, `ta`, `te`, `tt`, `ur`.

## Không làm

- Hiểu câu tìm kiếm tự nhiên bằng 86 ngôn ngữ mới: đó là bộ phân tích ngữ pháp, không phải chữ giao diện. Tìm theo tên và cú pháp `ext:`, `size:` chạy với mọi ngôn ngữ.
- Trang giới thiệu, `sfe` CLI và trình cài: không thuộc giao diện app.
- Ngôn ngữ chỉ có ở Windows 10: app yêu cầu Windows 11.

## Giới hạn

Bản dịch do máy làm, chưa có người bản ngữ đọc lại. Test chỉ chứng minh được đủ câu, đủ chỗ điền, đúng dạng số nhiều và đúng bộ chữ.
