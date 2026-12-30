//! Everything delegated to the Windows Shell. Most of it runs in `sfe-shell-host.exe` so a buggy
//! extension cannot take the app down. Each mode has a `*_host.rs` file here (app side) and a
//! matching file under `main.rs` (helper process side). Both sides communicate via one JSON line
//! per message over stdin/stdout.

mod apps;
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
mod processes;
mod quality_host;
mod recycle;
mod registry;
mod startup;
mod templates;
mod thumb_host;
pub mod wide;

use std::path::{Path, PathBuf};
use std::process::Child;

pub use apps::{InstalledApp, installed_apps, uninstall_app};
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
pub use processes::{OnlyOne, Process, ProcessId, front_exe, is_running, own_processes, program_name, sleep, wake};
pub use quality_host::{Judged, QUALITY, quality};
pub use recycle::{empty_recycle_bin, open_disk_cleanup, recycle_bin_size};
pub use startup::{StartupApp, set_startup_app, startup_apps};
pub use templates::{Template, new_templates};
pub use thumb_host::{Details, Props, THUMBS, ThumbAsk, ThumbHost, ThumbReply, ThumbRequest};

#[link(name = "user32")]
unsafe extern "system" {
    fn AllowSetForegroundWindow(process_id: u32) -> i32;
}

/// Allows the helper process window to appear in front of the app window.
fn allow_foreground(host: &Child) {
    unsafe { AllowSetForegroundWindow(host.id()) };
}

/// `sfe-shell-host.exe` sits next to the app executable.
pub fn host_beside(exe: &Path) -> PathBuf {
    exe.with_file_name("sfe-shell-host.exe")
}
