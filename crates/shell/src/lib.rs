//! Mọi việc nhờ Windows Shell làm. Phần lớn chạy trong `sfe-shell-host.exe`, để extension lỗi không
//! kéo app theo. Mỗi chế độ của nó có một file `*_host.rs` ở đây (phía app) và một file cùng việc bên
//! `main.rs` (phía tiến trình phụ). Hai bên nói chuyện bằng từng dòng JSON qua stdin/stdout.

mod browse_host;
mod drag;
mod find_host;
mod holders;
mod images_host;
mod menu_host;
mod ocr_host;
mod phash_host;
mod one_shot;
mod op_host;
pub mod paths;
mod pool;
mod recycle;
mod templates;
mod thumb_host;
pub mod wide;

use std::path::{Path, PathBuf};
use std::process::Child;

pub use browse_host::{BROWSE, BrowseRequest, ShellEntry, browse, browse_detached};
pub use drag::drag;
pub use find_host::{FIND, FindRequest, aqs, find};
pub use holders::holders;
pub use images_host::{IMAGES, ImageDone, ImageJob, convert_images};
pub use menu_host::{
    Action, DIRECT, LoadedMenu, MenuItem, MenuOutcome, Reply, Request, ShellHost, WinVerb, expired,
};
pub use ocr_host::{OCR, OcrText, ocr};
pub use phash_host::{Hashed, PHASH, phash};
pub use op_host::{OPS, OpRequest, run_op};
pub use recycle::{empty_recycle_bin, open_disk_cleanup, recycle_bin_size};
pub use templates::{Template, new_templates};
pub use thumb_host::{Details, Props, THUMBS, ThumbAsk, ThumbHost, ThumbReply, ThumbRequest};

#[link(name = "user32")]
unsafe extern "system" {
    fn AllowSetForegroundWindow(process_id: u32) -> i32;
}

/// Cho cửa sổ của tiến trình phụ hiện lên trước cửa sổ app.
fn allow_foreground(host: &Child) {
    unsafe { AllowSetForegroundWindow(host.id()) };
}

/// `sfe-shell-host.exe` nằm cạnh file chạy của app.
pub fn host_beside(exe: &Path) -> PathBuf {
    exe.with_file_name("sfe-shell-host.exe")
}
