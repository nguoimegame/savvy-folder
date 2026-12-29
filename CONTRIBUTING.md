# Đóng góp cho SavvyFolder

[English below](#contributing-in-english)

Cảm ơn bạn đã muốn giúp. Issue và PR viết tiếng Việt hay tiếng Anh đều được.

## Báo lỗi, đề xuất

- Mở [issue](https://github.com/nguoimegame/savvy-folder/issues) theo mẫu có sẵn. Xóa tên file và đường dẫn riêng tư khỏi ảnh chụp trước khi gửi.
- Lỗ hổng bảo mật: **không mở issue**, xem [SECURITY.md](SECURITY.md).
- Tính năng lớn: mở issue bàn trước khi viết code, để không mất công.

## Việc dễ bắt đầu

- **Sửa bản dịch.** Trừ tiếng Việt và tiếng Anh, bản dịch do máy làm. Sửa `ui/src/i18n/locales/<mã>.json`: giữ nguyên khóa tiếng Việt, chỉ sửa phần dịch.
- **Viết theme:** [hướng dẫn](docs/extending/theme.md).
- **Viết trình xem file:** [hướng dẫn](docs/extending/viewer.md).

## Sửa code

1. Cài công cụ và chạy bản dev theo [README](README.md#phát-triển). Cần Windows 11.
2. Đọc [kiến trúc](docs/architecture.md): phần nào giữ gì, thêm tính năng thì sửa ở đâu.
3. Tạo nhánh từ `main`: `feat/<ten>`, `fix/<ten>` hoặc `docs/<ten>`.
4. Có đổi hành vi thì thêm test. Mỗi PR làm một việc.
5. Chạy đủ trước khi mở PR:

```powershell
npm --prefix ui run build
```

```powershell
npm --prefix ui test -- --run
```

```powershell
cargo test --workspace --locked
```

Mã tính năng như `NAV-21` lấy từ [docs/feature-tracking.md](docs/feature-tracking.md). Không cần biết mã để gửi PR, người duy trì sẽ gắn giúp.

Thêm thư viện thì giấy phép của nó phải dùng được cùng GPL-3.0.

## Giấy phép

Bạn giữ bản quyền phần mình viết. Khi gửi PR, bạn đồng ý phát hành phần đó theo [GPL-3.0-only](LICENSE) và xác nhận mình có quyền làm vậy.

Mọi người tham gia theo [quy tắc ứng xử](CODE_OF_CONDUCT.md).

---

# Contributing in English

Thanks for helping. Issues and pull requests are welcome in Vietnamese or English.

## Bugs and ideas

- Open an [issue](https://github.com/nguoimegame/savvy-folder/issues) using a template. Remove private file names and paths from screenshots first.
- Security problems: **do not open an issue**, see [SECURITY.md](SECURITY.md).
- For a large feature, open an issue to discuss it before writing code.

## Good places to start

- **Fix a translation.** All languages except Vietnamese and English are machine-translated. Edit `ui/src/i18n/locales/<code>.json`: keep the Vietnamese keys and change only the translations.
- **Write a theme:** [guide](docs/extending/theme.md) (Vietnamese).
- **Write a file viewer:** [guide](docs/extending/viewer.md) (Vietnamese).

## Code

1. Install the tools and run the dev build as described in the [README](README.en.md#development). You need Windows 11.
2. Read the [architecture notes](docs/architecture.md) (Vietnamese). Code comments are in Vietnamese too; ask in an issue if something is unclear.
3. Branch from `main`: `feat/<name>`, `fix/<name>` or `docs/<name>`.
4. Add tests when behaviour changes. Keep each pull request to one topic.
5. Run the three commands [above](#sửa-code) before opening a pull request.

Interface text is written in Vietnamese in the code, with English in `ui/src/i18n/en.ts`. If you don't write Vietnamese, say so in the pull request and we will help.

New dependencies must have a license compatible with GPL-3.0.

## License

You keep the copyright to your work. By opening a pull request you agree to release it under [GPL-3.0-only](LICENSE) and confirm that you have the right to do so.

Everyone taking part follows the [code of conduct](CODE_OF_CONDUCT.md).
