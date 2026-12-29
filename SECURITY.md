# Bảo mật / Security

## Tiếng Việt

Tìm thấy lỗ hổng thì **đừng mở issue công khai**. Hãy [báo riêng qua GitHub](https://github.com/nguoimegame/savvy-folder/security/advisories/new) (tab **Security > Report a vulnerability**).

Nên ghi: phiên bản, các bước làm lại, kẻ xấu làm được gì. Chỉ bản phát hành mới nhất được sửa. Dự án do cá nhân duy trì nên không hứa thời hạn trả lời.

Đáng báo nhất:

- Trình xem file thoát khỏi khung cách ly, vào được mạng hoặc đọc file khác.
- File, file nén hay tên file độc hại làm app chạy lệnh, hoặc ghi ra ngoài thư mục đích.
- AI qua `sfe mcp` đọc được ngoài các thư mục đã cho phép.
- App gửi dữ liệu ra ngoài khi người dùng không bật.

## English

If you find a vulnerability, **please do not open a public issue**. [Report it privately on GitHub](https://github.com/nguoimegame/savvy-folder/security/advisories/new) (**Security > Report a vulnerability**).

Include the version, steps to reproduce, and what an attacker could do. Only the latest release gets fixes. This project is maintained by an individual, so there is no promised response time.

Most useful to report:

- A file viewer escaping its sandbox, reaching the network or reading other files.
- A malicious file, archive or file name that runs commands or writes outside the target folder.
- AI access through `sfe mcp` reading outside the allowed folders.
- The app sending data out when the user has not turned that on.
