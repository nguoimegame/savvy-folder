# Các mục còn lại của backlog

Làm lần lượt, mỗi mục một PR xếp chồng.

| Mã | Cách làm |
|---|---|
| WIN-7 | Cắt trong ZIP: giải nén tạm, đưa lên clipboard kiểu Cắt. Dán trong app thì chép ra (trùng tên thì đặt tên mới), đủ cả mới bỏ mục khỏi ZIP; không vào nhật ký hoàn tác |
| OPS-22 | Chép lên FTP bằng `curl.exe` của Windows; tài khoản đi qua stdin, không lên dòng lệnh |
| WIN-14 | 7z có mật khẩu đọc bằng crate `sevenz-rust2`; RAR nhờ 7-Zip đã cài |
| VIEW-21 | Lưu thêm mã file của NTFS cho mỗi nhãn; đường dẫn mất thì tìm lại theo mã |
| SYS-3 | Điện thoại, máy ảnh hiện ở cột trái khi đang cắm, duyệt qua Shell |
| SYS-9 | SFTP bằng `sftp.exe` của Windows, đăng nhập bằng khóa SSH; thư mục Dropbox, Google Drive, iCloud hiện ở cột trái |
| SYS-10 | Manifest của extension khai báo được lệnh; người dùng bật từng lệnh sau khi xem chương trình sẽ chạy |
| SYS-13 | Giao diện tiếng Anh: chữ tiếng Việt làm khóa, có bảng dịch, chọn trong Cài đặt |

## Không làm

- Công khai bản phát hành hay đổi repo sang public: là quyết định của chủ repo.
- Mật khẩu SFTP, FTP lưu trong app: không giữ bí mật của người dùng.
- Đọc RAR bằng mã UnRAR: giấy phép không hợp GPL.
- Bỏ mục khỏi ZIP khi dán ở app khác: app không biết việc dán đó đã xong hay chưa.
