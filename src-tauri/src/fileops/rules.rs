//! Luật tự sắp xếp: lưu luật, đề xuất file khớp luật, chuyển những file người dùng chọn.

use std::path::{Path, PathBuf};
use std::time::Duration;

use sfe_core::clock::now_ms;
use sfe_core::destinations::{self, Habit};
use sfe_core::error::SfeError;
use sfe_core::path::same_place;
use sfe_core::rules::{self, SortRule};
use sfe_core::settings::{data_dir, load_settings, update_settings};
use tauri::{State, WebviewWindow};

use super::cleanup::{CleanupItem, carry_out};
use super::engine::OpSummary;
use super::Files;
use crate::sessions::Sessions;
use crate::smart::{self, Cache, OCR_CACHE, PICTURES};
use crate::support::{blocking, change_settings, host_exe};

/// Ảnh, PDF chưa đọc thì đọc tối đa chừng này mỗi lần xem, để nút không hiện quá trễ.
const OCR_AT_ONCE: usize = 40;

fn matching(dir: &Path, all: &[SortRule]) -> Result<Vec<CleanupItem>, SfeError> {
    let mine: Vec<SortRule> = all.iter().filter(|r| same_place(&r.folder, dir)).cloned().collect();
    if mine.is_empty() {
        return Ok(Vec::new());
    }
    let mut pictures: Cache<String> = Cache::open(OCR_CACHE);
    let mut scans = std::collections::HashMap::<PathBuf, String>::new();
    if mine.iter().any(|r| !r.text_has.trim().is_empty()) {
        let (docs, _) = smart::collect(dir, &PICTURES, smart::WALKED, false);
        // Máy thiếu gói OCR thì vẫn áp được luật cho tài liệu chữ.
        let _ = smart::read_images(&host_exe()?, &docs, &mut pictures, OCR_AT_ONCE, Duration::from_secs(20));
        scans = docs.iter().filter_map(|d| Some((d.path.clone(), pictures.get(d)?.clone()))).collect();
    }
    // Ảnh, PDF chỉ so bằng chữ OCR: đọc thô một PDF sẽ ra cú pháp của nó và khớp luật sai.
    let text = |path: &Path| scans.get(path).cloned().unwrap_or_else(|| if smart::is_picture(path) { String::new() } else { smart::read_text(path) });
    let planned = rules::plan(dir, &mine, now_ms(), text).map_err(|e| SfeError::from_io(&e))?;
    Ok(planned
        .into_iter()
        .map(|p| CleanupItem { name: p.name, folder: Some(p.to.to_string_lossy().into_owned()), reason: p.rule, size: p.size })
        .collect())
}

fn saved() -> Vec<SortRule> {
    load_settings(&data_dir()).rules
}

#[tauri::command(async)]
pub fn sort_rules() -> Vec<SortRule> {
    saved()
}

#[tauri::command(async)]
pub fn set_sort_rules(rules: Vec<SortRule>) -> Result<(), SfeError> {
    rules.iter().try_for_each(rules::check)?;
    change_settings(|all| all.rules = rules)
}

#[tauri::command]
pub async fn rules_preview(sessions: State<'_, Sessions>, session: u32) -> Result<Vec<CleanupItem>, SfeError> {
    // Trong file nén hay trang ảo thì không có gì để chuyển.
    let Ok(dir) = sessions.shell_dir(session) else { return Ok(Vec::new()) };
    blocking(move || matching(&dir, &saved())).await
}

/// Đề xuất được tính lại, nên chỉ chuyển được file vẫn còn khớp luật.
#[tauri::command]
pub async fn rules_apply(window: WebviewWindow, files: State<'_, Files>, sessions: State<'_, Sessions>, session: u32, names: Vec<String>) -> Result<OpSummary, SfeError> {
    let dir = sessions.shell_dir(session)?;
    let operator = files.operator(&window);
    blocking(move || carry_out(&operator, &dir, matching(&dir, &saved())?, &names, "Đã chuyển")).await
}

/// Việc hay làm ở thư mục đang mở mà chưa có luật nào lo.
#[tauri::command]
pub async fn rule_habits(sessions: State<'_, Sessions>, session: u32) -> Result<Vec<Habit>, SfeError> {
    let Ok(dir) = sessions.shell_dir(session) else { return Ok(Vec::new()) };
    blocking(move || {
        let mut habits = destinations::habits(&data_dir(), &dir, now_ms());
        if !habits.is_empty() {
            let mine: Vec<SortRule> = saved().into_iter().filter(|r| same_place(&r.folder, &dir)).collect();
            habits.iter_mut().for_each(|h| h.exts.retain(|ext| !mine.iter().any(|r| rules::names_ext(r, ext))));
            habits.retain(|h| !h.exts.is_empty() && rules::check(&rule_for(&dir, h.exts.clone(), h.dest.clone(), "x".into(), String::new())).is_ok());
        }
        Ok(habits)
    })
    .await
}

fn rule_for(dir: &Path, exts: Vec<String>, dest: String, name: String, name_has: String) -> SortRule {
    SortRule { name, folder: dir.to_path_buf(), ext: exts.join(";"), name_has, dest, ..Default::default() }
}

/// Tạo luật từ một thói quen, xếp sau các luật đã có.
#[tauri::command]
pub async fn accept_habit(sessions: State<'_, Sessions>, session: u32, exts: Vec<String>, dest: String, name: String, name_has: String) -> Result<(), SfeError> {
    let dir = sessions.shell_dir(session)?;
    blocking(move || {
        let rule = rule_for(&dir, exts, dest, name.trim().into(), name_has.trim().into());
        rules::check(&rule)?;
        update_settings(&data_dir(), |all| {
            // Cửa sổ khác có thể vừa tạo đúng luật này.
            if !all.rules.contains(&rule) {
                all.rules.push(rule);
            }
            Ok(())
        })
        .map(drop)
    })
    .await
}

#[tauri::command]
pub async fn decline_habit(sessions: State<'_, Sessions>, session: u32, exts: Vec<String>, dest: String) -> Result<(), SfeError> {
    let dir = sessions.shell_dir(session)?;
    blocking(move || {
        destinations::decline(&data_dir(), &dir, Path::new(&dest), &exts);
        Ok(())
    })
    .await
}
