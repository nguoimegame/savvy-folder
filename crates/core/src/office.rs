//! Extracts text from Office documents (docx, xlsx, pptx) for preview. Does not reconstruct
//! formatting.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use zip::ZipArchive;

use crate::error::{ErrorCode, SfeError};
use crate::path::exact;
use crate::text::extension;

/// Cap how much of each internal entry is read so zip bombs cannot exhaust memory.
const PART: u64 = 4 << 20;
/// Maximum text length returned.
pub const MOST: usize = 100_000;

/// Text between `<text>` tags, inserting a newline when closing a `line` tag.
fn words(xml: &str, text: &str, line: &str, out: &mut String) {
    let mut inside = false;
    for (i, piece) in xml.split('<').enumerate() {
        let (tag, after) = if i == 0 { ("", piece) } else { piece.split_once('>').unwrap_or((piece, "")) };
        let closing = tag.starts_with('/');
        let name = tag.trim_start_matches('/').split([' ', '/']).next().unwrap_or("");
        if name == text {
            inside = !closing && !tag.ends_with('/');
        }
        if closing && name == line && !out.ends_with('\n') && !out.is_empty() {
            out.push('\n');
        }
        if name == "w:tab" || name == "w:br" {
            out.push(if name == "w:tab" { '\t' } else { '\n' });
        }
        if inside {
            let plain = after.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&");
            out.push_str(&plain);
        }
    }
}

pub fn text(path: &Path) -> Result<String, SfeError> {
    let broken = |what: &dyn std::fmt::Display| SfeError::new(ErrorCode::Io, format!("Không đọc được tài liệu: {what}"));
    let file = File::open(exact(path)).map_err(|e| SfeError::from_io(&e))?;
    let mut zip = ZipArchive::new(file).map_err(|e| broken(&e))?;
    let ext = extension(path);
    let (parts, tag, line): (Vec<String>, _, _) = match ext.as_str() {
        "docx" => (vec!["word/document.xml".into()], "w:t", "w:p"),
        "xlsx" => (vec!["xl/sharedStrings.xml".into()], "t", "si"),
        "pptx" => ((1..=200).map(|n| format!("ppt/slides/slide{n}.xml")).collect(), "a:t", "a:p"),
        _ => return Err(SfeError::new(ErrorCode::Unsupported, "Chỉ xem được docx, xlsx, pptx.")),
    };
    let mut out = String::new();
    for name in parts {
        let Ok(entry) = zip.by_name(&name) else { break };
        let mut xml = Vec::new();
        entry.take(PART).read_to_end(&mut xml).map_err(|e| broken(&e))?;
        words(&String::from_utf8_lossy(&xml), tag, line, &mut out);
        if out.len() >= MOST {
            break;
        }
    }
    if out.len() > MOST {
        let cut = (0..=MOST).rev().find(|&at| out.is_char_boundary(at)).unwrap_or(0);
        out.truncate(cut);
    }
    Ok(out)
}
