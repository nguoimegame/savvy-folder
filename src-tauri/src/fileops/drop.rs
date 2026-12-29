//! Thả file vào một thư mục: chép, dời hay tạo lối tắt.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use sfe_core::error::SfeError;
use sfe_core::fileop::{Journal, free_name};
use sfe_core::path::plain;
use tauri::{State, WebviewWindow};

use super::Files;
use super::engine::{OpSummary, created, same_path};
use super::zip::add_to_zip;
use crate::sessions::{Sessions, refuse_ambiguous};
use crate::support::blocking;

/// Việc người dùng chọn khi thả bằng chuột phải.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DropEffect {
    Copy,
    Move,
    Link,
}

/// Kéo thả không giữ phím nào: cùng ổ thì dời, khác ổ thì chép, như File Explorer.
fn moves(paths: &[PathBuf], dest: &Path, ctrl: bool, shift: bool) -> bool {
    let volume = |p: &Path| plain(p).components().next().map(|c| c.as_os_str().to_string_lossy().to_lowercase());
    !ctrl && (shift || paths.iter().all(|p| volume(p) == volume(dest)))
}

/// Tạo lối tắt trong `dir` trỏ tới từng mục, đặt tên theo `link_name` (`{0}` là tên mục); Ctrl Z xóa được.
fn link_into(journal: &Mutex<Journal>, paths: &[PathBuf], dir: &Path, link_name: &str) -> Result<OpSummary, SfeError> {
    let mut made = Vec::new();
    for target in paths {
        let Some(name) = target.file_name() else { continue };
        let link = dir.join(free_name(dir, &link_name.replace("{0}", &name.to_string_lossy()), ".lnk"));
        if let Err(e) = sfe_shell::paths::create_shortcut(&plain(target), &link) {
            created(journal, &made, String::new());
            return Err(e);
        }
        made.push(link);
    }
    Ok(created(journal, &made, format!("Đã tạo {} lối tắt", made.len())))
}

/// Thả file vào một thư mục: `id` là thư mục trong bảng đang hiện, không thì `path`.
#[tauri::command]
pub async fn file_drop(
    window: WebviewWindow,
    files: State<'_, Files>,
    sessions: State<'_, Sessions>,
    paths: Vec<PathBuf>,
    path: Option<PathBuf>,
    session: Option<u32>,
    id: Option<u32>,
    effect: Option<DropEffect>,
    link_name: String,
) -> Result<OpSummary, SfeError> {
    // Đọc phím ngay lúc nhận, trước khi người dùng kịp nhả.
    let (ctrl, shift) = (held(0x11), held(0x10));
    if let (Some(session), None, None) = (session, id, &path)
        && let Some((archive, inner)) = sessions.zip_of(session)
    {
        return add_to_zip(archive, inner, paths).await;
    }
    let dest = match (session, id, path) {
        (Some(session), Some(id), _) => sessions.shell_path(session, id)?,
        (_, _, Some(path)) => path,
        (Some(session), None, None) => sessions.shell_dir(session)?,
        _ => return Ok(OpSummary::only("")),
    };
    // Thả một thư mục lên chính nó hay vào bên trong nó thì không làm gì.
    if paths.iter().any(|p| plain(&dest).starts_with(plain(p))) {
        return Ok(OpSummary::only(""));
    }
    let operator = files.operator(&window);
    blocking(move || {
        // Đã chọn từ menu chuột phải thì không đoán theo phím và ổ đĩa nữa.
        let cut = match effect {
            Some(effect) => effect == DropEffect::Move,
            None => moves(&paths, &dest, ctrl, shift),
        };
        let dir = plain(&dest);
        refuse_ambiguous(std::slice::from_ref(&dir))?;
        if effect == Some(DropEffect::Link) {
            return link_into(&operator.journal, &paths, &dir, &link_name);
        }
        // Thả lại đúng chỗ cũ là kéo nhầm: im lặng.
        if cut && paths.iter().all(|p| p.parent().is_some_and(|parent| same_path(parent, &dir))) {
            return Ok(OpSummary::only(""));
        }
        Ok(operator.paste(Some((paths, cut)), &dir)?.0)
    })
    .await
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetAsyncKeyState(key: i32) -> i16;
    fn GetSystemMetrics(index: i32) -> i32;
}

/// Nút chuột phải có đang được giữ không.
#[tauri::command]
pub fn right_held() -> bool {
    // Đổi nút chuột (SM_SWAPBUTTON) thì nút "phải" là nút vật lý bên trái.
    let swapped = unsafe { GetSystemMetrics(23) } != 0;
    held(if swapped { 0x01 } else { 0x02 })
}

fn held(key: i32) -> bool {
    unsafe { GetAsyncKeyState(key) < 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drop_moves_within_a_volume_and_copies_across() {
        let from = vec![PathBuf::from(r"C:\a\x.txt")];
        assert!(moves(&from, Path::new(r"c:\b"), false, false));
        assert!(!moves(&from, Path::new(r"D:\b"), false, false));
        assert!(moves(&from, Path::new(r"D:\b"), false, true));
        assert!(!moves(&from, Path::new(r"C:\b"), true, false));
    }

    #[test]
    fn right_drop_makes_shortcuts_that_point_at_the_items() {
        let d = tempfile::tempdir().unwrap();
        let target = d.path().join("kho");
        let into = d.path().join("vao");
        std::fs::create_dir(&target).unwrap();
        std::fs::create_dir(&into).unwrap();
        let journal = Mutex::new(Journal::default());
        let summary = link_into(&journal, std::slice::from_ref(&target), &into, "{0} - Lối tắt").unwrap();
        assert_eq!(summary.names, ["kho - Lối tắt.lnk"]);
        assert!(into.join("kho - Lối tắt.lnk").metadata().unwrap().len() > 0);
    }
}
