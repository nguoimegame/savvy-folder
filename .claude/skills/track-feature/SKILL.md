---
name: track-feature
description: Use when starting, finishing or proposing a feature in this repo - picking work from the backlog, writing a spec or plan, naming a branch, committing, opening a PR, or marking a feature code such as NAV-21 or OPS-15 as done.
---

# Theo dõi tính năng

Nguồn duy nhất về việc còn lại: `docs/feature-tracking.md`. Tài liệu, commit và PR viết tiếng Việt; riêng README viết tiếng Anh.

| Lúc | Việc |
|---|---|
| Nhận việc | Tìm mã trong `docs/feature-tracking.md`. Chưa có thì thêm dòng với số kế tiếp của nhóm |
| Thiết kế | `docs/superpowers/specs/YYYY-MM-DD-<ten>-design.md`: bảng Mã / Cách làm, và phần Không làm kèm lý do |
| Việc nhiều bước | `docs/superpowers/plans/YYYY-MM-DD-<ten>.md` |
| Bắt đầu | Nhánh `feat/<ten>`, `fix/<ten>` hoặc `docs/<ten>`; cuối dòng của mã ghi `(đang làm: <nhánh>)` |
| Commit | `feat: <mô tả> (MÃ-1, MÃ-2)`, `fix: ...`, `docs: ...` |
| Mở PR | Thân PR: link spec, từng mã làm gì, **Đã kiểm tra**, **Giới hạn** hoặc chưa thử. Thay ghi chú đang làm bằng link PR |
| Đã vào `main` | Đổi `[ ]` thành `[x]` |
| Đo cổng hoặc thử tay | Ghi số và ngày vào `docs/gates/` |

- Nhóm mã: `NAV` điều hướng, `VIEW` danh sách, `SEL` chọn file, `OPS` thao tác file, `WIN` lệnh của Windows, `FIND` tìm kiếm, `PREV` xem trước, `SYS` hệ thống.
- Mã không đổi và không dùng lại, kể cả khi bỏ tính năng.
- `[x]` nghĩa là đã merge. PR còn mở thì vẫn là `[ ]`.
- Quyết định không làm: chuyển dòng xuống mục "Không làm", kèm lý do.
- Đổi định dạng theme, manifest, SDK trình xem hoặc công cụ MCP: sửa `docs/extending/` trong cùng PR. File `.schema.json` do `sfe schema theme` và `sfe schema manifest` in ra, không sửa tay.
- PR phụ thuộc PR chưa merge thì ghi "Xếp chồng trên" PR đó. Merge là việc của người dùng.
