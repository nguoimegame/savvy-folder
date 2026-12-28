//! Tổng dung lượng một thư mục, để hiện ngay trong danh sách.

use std::os::windows::fs::MetadataExt;
use std::path::Path;

use crate::attributes::is_cloud_only;
use crate::path::exact;

/// Cộng mọi file bên dưới `root`. Không đi theo junction, symlink; file chỉ có trên mây tính là 0;
/// thư mục không đọc được thì bỏ qua. `None` khi `stop` bảo dừng.
pub fn folder_size(root: &Path, stop: impl Fn() -> bool) -> Option<u64> {
    let mut total = 0u64;
    let mut pending = vec![exact(root)];
    while let Some(dir) = pending.pop() {
        if stop() {
            return None;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                pending.push(entry.path().into());
            } else if !is_cloud_only(meta.file_attributes()) {
                total += meta.len();
            }
        }
    }
    Some(total)
}
