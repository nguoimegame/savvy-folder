//! Tổng kết một thư mục: những file có lẽ bỏ được, mỗi file một lý do.

use std::collections::HashSet;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::attributes::{is_link, is_off_limits};
use crate::cleanup::{INSTALLER_AGE_MS, is_installer_ext};
use crate::clock::unix_ms;
use crate::duplicates::{self, DupFile};
use crate::path::{exact, is_ambiguous};
use crate::text::fold;
use crate::versions;

const DAY_MS: i64 = 86_400_000;
/// Vừa tải thì có thể là bản mới của chương trình đang có, chưa kịp cài.
const JUST_GOT_MS: i64 = 7 * DAY_MS;
const UNUSED_MS: i64 = 180 * DAY_MS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Installer,
    Duplicate,
    OldVersion,
    Unused,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub name: String,
    pub kind: Kind,
    pub size: u64,
    pub modified_ms: i64,
    /// Lần cuối thấy file được tải về, sửa hay mở.
    pub used_ms: i64,
    /// File được giữ lại thay cho file này: bản trùng, hay phiên bản mới hơn.
    pub kept: Option<String>,
    /// Chương trình đã cài có vẻ từ bộ cài này.
    pub program: Option<String>,
    /// Lúc file tới thư mục này: ngày tạo, hoặc ngày sửa nếu muộn hơn.
    #[serde(skip)]
    got_ms: i64,
    /// Cỡ và giờ sửa của file được giữ lại, lúc xét.
    #[serde(skip)]
    kept_was: (u64, i64),
}

/// Từ không nói bộ cài là của chương trình nào.
const NOISE: [&str; 26] = [
    "setup", "installer", "install", "win", "win32", "win64", "windows", "microsoft", "x64", "x86", "amd64", "arm64", "update", "desktop", "client", "user", "portable", "full",
    "free", "release", "stable", "latest", "online", "offline", "driver", "drivers",
];

fn words(text: &str) -> Vec<String> {
    fold(text).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// Chương trình trong `programs` mang tên của bộ cài `stem`, ví dụ `ChromeSetup` và `Google Chrome`.
fn program_of<'a>(stem: &str, programs: &'a [String]) -> Option<&'a String> {
    let names: Vec<String> = words(stem).into_iter().filter_map(|mut word| {
        while let Some(shorter) = ["setup", "installer", "install"].iter().find_map(|end| word.strip_suffix(end)) {
            word.truncate(shorter.len());
        }
        (word.chars().filter(|c| c.is_alphabetic()).count() >= 4 && !NOISE.contains(&word.as_str())).then_some(word)
    }).collect();
    if names.is_empty() {
        return None;
    }
    // Mọi từ đều phải có: `Google-Earth-Setup` không phải của `Google Chrome`.
    programs.iter().find(|program| {
        let words = words(program);
        let whole = words.concat();
        names.iter().all(|name| words.contains(name) || (name.len() >= 6 && whole.starts_with(name.as_str())))
    })
}

/// `.exe` có phải bộ cài không. Nhiều `.exe` là chương trình chạy thẳng, xóa đi là mất chương trình:
/// chỉ nhận khi tên nói là bộ cài, hoặc mang tên một chương trình đã cài kèm số phiên bản.
fn installs(stem: &str, program: Option<&String>) -> bool {
    let name = fold(stem);
    if name.contains("unins") {
        return false;
    }
    let version = |word: &String| word.trim_start_matches('v').starts_with(|c: char| c.is_ascii_digit());
    name.contains("setup") || name.contains("install") || (program.is_some() && words(stem).iter().any(version))
}

/// Xét các file nằm ngay trong `dir`. Mỗi file chỉ thuộc nhóm đầu tiên hợp với nó, và file được giữ lại
/// thay cho file khác thì không bị kể là lâu không dùng, nên bỏ hết danh sách vẫn còn một bản.
pub fn look(dir: &Path, now_ms: i64, programs: &[String]) -> std::io::Result<Vec<Item>> {
    let mut left: Vec<Item> = Vec::new();
    for entry in std::fs::read_dir(exact(dir))?.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        let Ok(name) = entry.file_name().into_string() else { continue };
        if meta.is_dir() || is_link(&meta) || is_off_limits(meta.file_attributes()) || is_ambiguous(Path::new(&name)) {
            continue;
        }
        let modified_ms = unix_ms(meta.last_write_time());
        // Ổ không ghi giờ mở thì giờ ấy là 0 hoặc cũ, không làm sai mốc mới nhất.
        let got_ms = modified_ms.max(unix_ms(meta.creation_time()));
        let used_ms = got_ms.max(unix_ms(meta.last_access_time()));
        left.push(Item { name, kind: Kind::Unused, size: meta.file_size(), modified_ms, used_ms, kept: None, program: None, got_ms, kept_was: (0, 0) });
    }
    let mut found: Vec<Item> = Vec::new();

    left.retain_mut(|item| {
        let path = Path::new(&item.name);
        if !path.extension().is_some_and(|e| is_installer_ext(&e.to_string_lossy())) {
            return true;
        }
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let program = program_of(&stem, programs);
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) && !installs(&stem, program) {
            return true;
        }
        let age = now_ms - item.got_ms;
        item.program = program.filter(|_| age > JUST_GOT_MS).cloned();
        if item.program.is_none() && age <= INSTALLER_AGE_MS {
            return true;
        }
        item.kind = Kind::Installer;
        found.push(item.clone());
        false
    });

    let mut kept: HashSet<String> = HashSet::new();
    let mut replaced = |left: &mut Vec<Item>, kind: Kind, keeper: &str, others: &[String]| {
        kept.insert(keeper.to_string());
        let kept_was = left.iter().find(|i| i.name == keeper).map_or((0, 0), |i| (i.size, i.modified_ms));
        left.retain_mut(|item| {
            if !others.contains(&item.name) {
                return true;
            }
            item.kind = kind;
            item.kept = Some(keeper.to_string());
            item.kept_was = kept_was;
            found.push(item.clone());
            false
        });
    };
    let mut copied: HashSet<String> = HashSet::new();
    let name_of = |path: &PathBuf| path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    for group in duplicates::among(left.iter().map(|i| (DupFile { path: dir.join(&i.name), modified_ms: i.modified_ms }, i.size))) {
        let mut names: Vec<(usize, i64, String)> = group.files.iter().map(|f| (name_of(&f.path).chars().count(), f.modified_ms, name_of(&f.path))).collect();
        // Tên ngắn nhất thường là bản gốc: `a.pdf` chứ không phải `a (1).pdf`.
        names.sort();
        let names: Vec<String> = names.into_iter().map(|n| n.2).collect();
        replaced(&mut left, Kind::Duplicate, &names[0], &names[1..]);
        copied.insert(names[0].clone());
    }

    let documents: Vec<(String, i64)> = left
        .iter()
        .filter(|i| Path::new(&i.name).extension().is_some_and(|e| versions::DOCUMENTS.iter().any(|d| e.eq_ignore_ascii_case(d))))
        .map(|i| (i.name.clone(), i.modified_ms))
        .collect();
    let listed: Vec<(&str, i64)> = documents.iter().map(|(name, modified)| (name.as_str(), *modified)).collect();
    for group in versions::group(&listed) {
        let names: Vec<String> = group.iter().map(|&at| documents[at].0.clone()).collect();
        // File đang được giữ thay cho bản trùng thì không kể tiếp là bản cũ: bỏ nốt nó là mất nội dung ấy.
        let old: Vec<String> = names[1..].iter().filter(|name| !copied.contains(*name)).cloned().collect();
        if !old.is_empty() {
            replaced(&mut left, Kind::OldVersion, &names[0], &old);
        }
    }

    found.extend(left.into_iter().filter(|i| now_ms - i.used_ms > UNUSED_MS && !kept.contains(&i.name)));
    found.sort_by(|a, b| a.kind.cmp(&b.kind).then(b.size.cmp(&a.size)).then_with(|| a.name.cmp(&b.name)));
    Ok(found)
}

/// Từ lúc xét tới giờ, file này và file được giữ lại thay nó có còn nguyên không.
pub fn unchanged(dir: &Path, item: &Item) -> bool {
    let is = |name: &str, was: (u64, i64)| {
        std::fs::symlink_metadata(exact(&dir.join(name))).is_ok_and(|meta| !is_link(&meta) && (meta.file_size(), unix_ms(meta.last_write_time())) == was)
    };
    is(&item.name, (item.size, item.modified_ms)) && item.kept.as_ref().is_none_or(|kept| is(kept, item.kept_was))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installers_are_matched_to_programs_by_name() {
        let programs: Vec<String> = ["Google Chrome", "Python 3.12.1 (64-bit)", "Node.js", "Microsoft Visual C++ 2015"].map(String::from).to_vec();
        let found = |stem: &str| program_of(stem, &programs).map(String::as_str);
        assert_eq!(found("ChromeSetup"), Some("Google Chrome"));
        assert_eq!(found("googlechromestandaloneenterprise64"), None);
        assert_eq!(found("python-3.12.1-amd64"), Some("Python 3.12.1 (64-bit)"));
        assert_eq!(found("node-v20.1.0-x64"), Some("Node.js"));
        // Cùng hãng nhưng là chương trình khác.
        assert_eq!(found("Google-Earth-Setup"), None);
        for other in ["setup", "Windows-Update", "VLC", "app", "12345"] {
            assert_eq!(found(other), None, "{other}");
        }
    }
}
