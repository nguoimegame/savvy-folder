# Kết quả kiểm tra: thao tác file

Máy đo: cùng máy với giai đoạn 1. Bản release.

## Tự động (25/12/2026)
- `cargo test --workspace --locked`: đạt hết.
- `npm --prefix ui test -- --run`: 190 đạt; `npm --prefix ui run build`: đạt.
- `node scripts/gate-scroll.mjs`: dòng đầu 43 ms (dưới 100), cuộn p95 16,8 ms (tối đa 20), RAM rảnh 215 MB (dưới 300).

## Chạy thử trong app thật, chỉ với file mẫu (25/12/2026)
Đạt: Ctrl Shift N rồi đặt tên; F2 đổi tên giữ đuôi; Ctrl C rồi Ctrl V sang thư mục khác; Delete vào Thùng rác; Ctrl Z lấy lại.
Dán lần hai vào chỗ đã có file cùng tên: hộp thoại "Replace or Skip Files" của Windows hiện ra.

## Cần người thử tay (chỉ dùng file mẫu)
1. Hộp thoại trùng tên: chọn Thay thế, rồi Ctrl Z. App phải báo mục đã ghi đè không khôi phục được.
2. Chép file lớn: xem tiến độ, bấm Dừng giữa chừng, rồi Ctrl Z.
3. Cắt trong app rồi dán ở File Explorer, và ngược lại.
4. Xóa trên USB hoặc ổ mạng: Windows phải hỏi trước khi xóa hẳn.
5. Delete, Paste, Rename chọn từ menu chuột phải.
6. Đóng app lúc đang chép: hộp thoại chép phải chạy nốt.
7. Hộp thoại của Windows có hiện trước cửa sổ app không.
