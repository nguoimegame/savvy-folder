//! Luật tự sắp xếp: file nào trong một thư mục nên chuyển đi đâu. Chỉ đề xuất, không đụng vào file.

use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::attributes::{is_link, is_off_limits};
use crate::clock::{local_date, modified_ms};
use crate::error::{ErrorCode, SfeError};
use crate::path::{exact, is_ambiguous, same_place};
use crate::text::fold;
use crate::zone;

const DAY_MS: i64 = 86_400_000;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SortRule {
    pub name: String,
    /// Chỉ xét file nằm ngay trong thư mục này.
    pub folder: PathBuf,
    /// Đuôi file, cách nhau bằng `;`. Trống: mọi đuôi.
    pub ext: String,
    pub name_has: String,
    /// Chữ có trong nội dung, không kể dấu và hoa thường.
    pub text_has: String,
    /// Sửa từ ít nhất chừng này ngày trước. 0: không xét.
    pub older_days: u32,
    /// Tên miền mà file được tải từ đó, ví dụ `github.com`.
    pub from_site: String,
    /// Thư mục đích, đầy đủ hoặc tính từ `folder`; `{nam}`, `{thang}` theo ngày sửa của file.
    pub dest: String,
}

/// Một file nên chuyển đi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    pub name: String,
    pub rule: String,
    pub to: PathBuf,
    pub size: u64,
}

fn extensions(rule: &SortRule) -> impl Iterator<Item = &str> {
    rule.ext.split([';', ',', ' ']).map(|e| e.trim().trim_start_matches("*.").trim_start_matches('.')).filter(|e| !e.is_empty())
}

/// Luật này đã nói rõ phải làm gì với file đuôi `ext`.
pub fn names_ext(rule: &SortRule, ext: &str) -> bool {
    extensions(rule).any(|e| e.to_lowercase() == ext.to_lowercase())
}

/// Thư mục đích của một file sửa vào tháng `month` năm `year`.
fn target(rule: &SortRule, year: i32, month: u32) -> PathBuf {
    let dest = rule.dest.replace("{nam}", &year.to_string()).replace("{thang}", &format!("{month:02}"));
    rule.folder.join(dest.trim().replace('/', "\\"))
}

/// Luật phải có tên, thư mục đầy đủ, ít nhất một điều kiện, và đích không đi ngược lên trên.
pub fn check(rule: &SortRule) -> Result<(), SfeError> {
    let bad = |why: &str| Err(SfeError::new(ErrorCode::Invalid, why));
    if rule.name.trim().is_empty() {
        return bad("Luật cần có tên.");
    }
    if !rule.folder.is_absolute() {
        return bad("Thư mục nguồn phải là đường dẫn đầy đủ.");
    }
    if extensions(rule).next().is_none() && rule.name_has.trim().is_empty() && rule.text_has.trim().is_empty() && rule.from_site.trim().is_empty() && rule.older_days == 0 {
        return bad("Luật cần ít nhất một điều kiện.");
    }
    if !rule.from_site.trim().is_empty() && zone::wanted_site(&rule.from_site).is_none() {
        return bad("Tên trang tải về không hợp lệ.");
    }
    let dest = Path::new(rule.dest.trim());
    // Tên như `a.` hay `CON`: Windows tạo ra thư mục khó xóa, hoặc hiểu thành chỗ khác.
    if is_ambiguous(&rule.folder) || is_ambiguous(&target(rule, 2000, 1)) {
        return bad("Thư mục đích không hợp lệ.");
    }
    // Ký tự Windows không cho đặt tên: báo ngay lúc lưu, đừng để tới lúc chuyển mới hỏng.
    if dest.components().any(|c| matches!(c, Component::Normal(name) if name.to_string_lossy().contains(['<', '>', ':', '"', '|', '?', '*']))) {
        return bad("Thư mục đích không hợp lệ.");
    }
    // `\x` và `C:x` phụ thuộc ổ hay thư mục hiện hành.
    let half = !dest.is_absolute() && dest.components().any(|c| matches!(c, Component::RootDir | Component::Prefix(_)));
    if rule.dest.trim().is_empty() || half || dest.components().any(|c| matches!(c, Component::ParentDir | Component::CurDir)) || same_place(&target(rule, 2000, 1), &rule.folder) {
        return bad("Thư mục đích không hợp lệ.");
    }
    Ok(())
}

/// Để tìm một cụm từ dù nó bị ngắt qua hai dòng.
fn one_line(text: &str) -> String {
    fold(text).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Các file ngay trong `dir` khớp một luật của thư mục ấy; luật đứng trước được ưu tiên.
/// `text` chỉ được gọi khi mọi điều kiện khác đã khớp, vì đọc nội dung tốn thời gian.
pub fn plan(dir: &Path, rules: &[SortRule], now_ms: i64, mut text: impl FnMut(&Path) -> String) -> std::io::Result<Vec<Planned>> {
    let rules: Vec<&SortRule> = rules.iter().filter(|r| check(r).is_ok() && same_place(&r.folder, dir)).collect();
    if rules.is_empty() {
        return Ok(Vec::new());
    }
    let mut planned = Vec::new();
    for entry in std::fs::read_dir(exact(dir))? {
        let Ok(entry) = entry else { continue };
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_dir() || is_link(&meta) || is_off_limits(meta.file_attributes()) {
            continue;
        }
        let Ok(name) = entry.file_name().into_string() else { continue };
        let path = dir.join(&name);
        // Shell cắt dấu chấm, dấu cách cuối: chuyển `a.txt.` có thể thành chuyển nhầm `a.txt`.
        if is_ambiguous(Path::new(&name)) {
            continue;
        }
        let folded = fold(&name);
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let modified = modified_ms(&meta);
        let mut read: Option<String> = None;
        let mut source: Option<Option<zone::Source>> = None;
        let found = rules.iter().find(|r| {
            let wanted: Vec<&str> = extensions(r).collect();
            (wanted.is_empty() || wanted.iter().any(|w| w.to_lowercase() == ext))
                && (r.name_has.trim().is_empty() || folded.contains(&fold(r.name_has.trim())))
                && (r.from_site.trim().is_empty() || source.get_or_insert_with(|| zone::source_of(&path)).as_ref().is_some_and(|s| zone::comes_from(s, &r.from_site)))
                && (r.older_days == 0 || now_ms - modified >= i64::from(r.older_days) * DAY_MS)
                && (r.text_has.trim().is_empty() || read.get_or_insert_with(|| one_line(&text(&path))).contains(&one_line(&r.text_has)))
        });
        if let Some(rule) = found {
            let (year, month, _) = local_date(modified);
            let to = target(rule, year, month);
            // Thư mục theo năm mà đang đứng đúng trong đó thì không có gì để chuyển.
            if !same_place(&to, dir) {
                planned.push(Planned { name, rule: rule.name.clone(), to, size: meta.len() });
            }
        }
    }
    planned.sort_by_key(|p| p.name.to_lowercase());
    Ok(planned)
}
