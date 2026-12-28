# Trang giới thiệu trên GitHub Pages

Ngày 29/12/2026. Mục tiêu: người dùng Windows 11 mở trang là hiểu SavvyFolder hơn File Explorer ở đâu, rồi sang GitHub hoặc tự build.

| Mã | Cách làm |
|---|---|
| SYS-12 | Trang tĩnh trong `site/` (HTML, CSS, JS thuần), `.github/workflows/pages.yml` đưa riêng thư mục này lên Pages |

## Thiết kế

- Nhìn giống app: màu từ `themes/*.json`, nét nền từ `Backdrop.tsx`, chữ Segoe UI Variable. Theo sáng/tối của Windows.
- Thứ tự: ảnh app có vạch kéo sáng/tối, ô tìm thử, bản đồ dung lượng, so sánh với File Explorer, an toàn, tính năng khác, cách cài.
- Ô tìm thử là bản mô phỏng bằng JS trên 22 file mẫu, theo cú pháp của `crates/core/src/search/query.rs`. Đổi cú pháp trong app thì sửa cả đây.
- Ảnh chụp từ bản release với file mẫu. Số đo lấy từ README, giữ cả hàng File Explorer thắng. Đo lại thì sửa cả hai nơi.
- Không tải gì từ máy chủ khác: không font ngoài, không đo lượt xem.

## Cách khác đã xét

- Pages từ `/docs` trên `main`: không cần workflow, nhưng đưa cả spec và plan lên web.
- Dựng bằng Vite hoặc trình tạo trang: thêm bước build cho một trang duy nhất.

## Không làm

- Nút tải app: chưa có bản phát hành công khai.
- Bản tiếng Anh: giao diện app đang chỉ có tiếng Việt.
- Tên miền riêng: chưa mua.

## Đăng trang

Pages đã bật ngày 29/12/2026, Source là GitHub Actions. Mỗi lần `site/` đổi trên `main` thì workflow `pages` tự đăng lại; chạy tay được ở tab Actions.

Repo private vẫn đăng được, nhưng trang thì ai cũng xem được. Khi repo còn private, các link GitHub trên trang báo 404 với người ngoài.

Địa chỉ: `https://nguoimegame.github.io/savvy-folder/`.
