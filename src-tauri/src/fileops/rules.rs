//! Auto-sorting rules: store rules, suggest matching files, and move files the user selects.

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

/// Read at most this many unread images/PDFs per check so the button doesn't appear too late.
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
        // Even without an OCR pack installed, rules still apply to text documents.
        let _ = smart::read_images(&host_exe()?, &docs, &mut pictures, OCR_AT_ONCE, Duration::from_secs(20));
        scans = docs.iter().filter_map(|d| Some((d.path.clone(), pictures.get(d)?.clone()))).collect();
    }
    // Match images and PDFs only via OCR text: raw PDF bytes contain PDF syntax and false-match rules.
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
    // Nothing to move inside an archive or virtual page.
    let Ok(dir) = sessions.shell_dir(session) else { return Ok(Vec::new()) };
    blocking(move || matching(&dir, &saved())).await
}

/// Suggestions are recomputed, so only files that still match a rule can be moved.
#[tauri::command]
pub async fn rules_apply(window: WebviewWindow, files: State<'_, Files>, sessions: State<'_, Sessions>, session: u32, names: Vec<String>) -> Result<OpSummary, SfeError> {
    let dir = sessions.shell_dir(session)?;
    let operator = files.operator(&window);
    blocking(move || carry_out(&operator, &dir, matching(&dir, &saved())?, &names, "Đã chuyển")).await
}

/// Recurring actions in the open folder not yet covered by any rule.
#[tauri::command]
pub async fn rule_habits(sessions: State<'_, Sessions>, session: u32) -> Result<Vec<Habit>, SfeError> {
    let Ok(dir) = sessions.shell_dir(session) else { return Ok(Vec::new()) };
    blocking(move || {
        let mine: Vec<SortRule> = saved().into_iter().filter(|r| same_place(&r.folder, &dir)).collect();
        let mut habits = destinations::habits(&data_dir(), &dir, now_ms(), |ext| mine.iter().any(|r| rules::names_ext(r, ext)));
        habits.retain(|h| rules::check(&rule_for(&dir, h.exts.clone(), h.dest.clone(), "x".into(), String::new())).is_ok());
        Ok(habits)
    })
    .await
}

fn rule_for(dir: &Path, exts: Vec<String>, dest: String, name: String, name_has: String) -> SortRule {
    SortRule { name, folder: dir.to_path_buf(), ext: exts.join(";"), name_has, dest, ..Default::default() }
}

/// Creates a rule from a habit, appended after existing rules.
#[tauri::command]
pub async fn accept_habit(sessions: State<'_, Sessions>, session: u32, exts: Vec<String>, dest: String, name: String, name_has: String) -> Result<(), SfeError> {
    let dir = sessions.shell_dir(session)?;
    blocking(move || {
        let rule = rule_for(&dir, exts, dest, name.trim().into(), name_has.trim().into());
        rules::check(&rule)?;
        update_settings(&data_dir(), |all| {
            // Another window may have just created this exact rule.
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
