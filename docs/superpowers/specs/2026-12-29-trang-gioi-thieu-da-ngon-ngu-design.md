# Trang giới thiệu bằng 12 ngôn ngữ (SYS-18)

Ngày 29/12/2026. Người dùng yêu cầu: "thêm multi language cho static page này, hỗ trợ 12 ngôn ngữ phổ biến nhất". Các lựa chọn dưới đây do Claude chọn, theo lời dặn tự quyết thiết kế.

**12 ngôn ngữ:** Việt, Anh, Trung (giản thể), Hindi, Tây Ban Nha, Ả Rập, Pháp, Bồ Đào Nha (Brazil), Nga, Indonesia, Đức, Nhật. Chọn theo số người nói, có ưu tiên tiếng được dùng nhiều trên web: vì vậy có Đức và Nhật, chưa có Bengal và Urdu.

## Cách tiếp cận

| Cách | Được | Mất |
|---|---|---|
| **Mỗi ngôn ngữ một trang tĩnh, ghép từ một khung lúc đưa lên Pages (chọn)** | Máy tìm kiếm thấy từng tiếng; chia sẻ đúng tiếng; tắt script vẫn đọc và đổi tiếng được | Cần một bước ghép |
| Một trang, script đổi chữ | Không cần ghép | Máy tìm kiếm chỉ thấy tiếng Việt; chữ nháy khi mở |
| 12 file HTML viết tay | Không cần script | Sửa một chỗ phải sửa 12 lần |

## Cách làm

| Phần | Cách làm |
|---|---|
| Khung và chữ | `site/template.html` và `site/i18n/<mã>.json` |
| Ghép | `node scripts/build-site.mjs` ra `target/site`; `pages.yml` chạy đúng lệnh này. Thiếu câu, sai thẻ, sai chỗ điền thì dừng, trang cũ giữ nguyên |
| Địa chỉ | Tiếng Việt ở gốc như cũ, tiếng khác ở `/en/`, `/ja/`…; có `hreflang` và `canonical` riêng |
| Đổi tiếng | Danh sách ở đầu trang, tên viết bằng chính tiếng đó |
| Trình duyệt dùng tiếng khác | Một dòng mời ở trên cùng, bằng tiếng của người xem. Bấm hoặc đóng thì không mời lại |
| Ô tìm thử | File mẫu dịch theo tiếng. Tiếng có dấu thì cho thấy tìm không cần dấu (`отчет` ra `Отчёт`); tiếng không có dấu thì cho thấy tìm bằng hai chữ trong tên |
| Phải sang trái | Tiếng Ả Rập: `dir="rtl"`, CSS dùng thuộc tính logic; lệnh, phím và ảnh so sánh vẫn trái sang phải |
| Ảnh | `node scripts/shots.mjs` mở bản release ở tiếng Anh với file mẫu của trang tiếng Anh, rồi chụp lại mọi ảnh trong `site/images` và `docs/images/app.png` |
| Ra bản mới | Chỉ sửa `RELEASE` ở đầu `scripts/build-site.mjs` |

## Không làm

- Tự chuyển trang theo ngôn ngữ trình duyệt: Google đọc trang bằng tiếng Anh nên trang tiếng Việt ở gốc có thể mất khỏi kết quả tìm kiếm, và người xem không quay lại được trang vừa mở.
- Chụp ảnh app riêng cho từng ngôn ngữ: mọi trang và README dùng chung một bộ ảnh tiếng Anh.
- Dịch README và tài liệu trên GitHub: link từ trang vẫn dẫn tới bản tiếng Việt.

## Giới hạn

Bản dịch do máy làm, chưa có người bản ngữ đọc lại. Script ghép chỉ chứng minh được đủ câu và đúng dạng.
