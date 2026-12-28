# Thanh địa chỉ (1B) Implementation Plan

**Goal:** NAV-8 đến NAV-13.
**Spec:** docs/superpowers/specs/2026-12-28-address-bar-design.md
**Thực thi:** làm trong phiên này, TDD, commit theo task.

## Review Focus
- Gõ nhanh: gợi ý của chữ cũ về muộn không được đè chữ mới.
- Đổi tab trong lúc địa chỉ đang được phân giải: không nhảy nhầm tab.
- `%BIẾN%` không tồn tại, chuỗi chỉ có `%`.
- Lối tắt hỏng hoặc đích đã xóa: mở như cũ, Windows báo lỗi.
- Nút chuột 4/5 khi đang mở Cài đặt: không làm gì.

## Task 1: backend
`crates/shell/src/paths.rs`: `shell_folder(&str) -> Result<PathBuf, SfeError>`, `link_target(&Path) -> Option<PathBuf>`.
`src-tauri/src/nav.rs`: lệnh `resolve_address(text) -> String`, `suggest(text, show_hidden) -> Vec<Named{name,path}>`, `subfolders(path, show_hidden) -> Vec<Named>`, `link_folder(session, id) -> Option<String>`.
Test: biến môi trường, tách cha/đầu tên, lọc ẩn, đích lối tắt tạo thật.

## Task 2: ô địa chỉ
`ui/src/nav/typed.ts` (load/add, 20), `ui/src/nav/AddressInput.tsx`; `TopBar` nhận `suggest(text)`, `onGo` cho crumb, `onTyped(text)` cho chữ gõ.

## Task 3: menu `›`, lịch sử Back, nút chuột, lối tắt
`useHistory.jump(h, delta)`; `TopBar` thêm menu; `App` thêm mouseup 3/4 và `open()` gọi `linkFolder` cho đuôi `lnk`.
