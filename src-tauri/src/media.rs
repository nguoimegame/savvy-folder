//! `http://sfe-file.localhost/<session>/<id>`: PDF, video, and audio for the selected item, so the
//! details pane can play it directly. Only these types are served, so no file can execute code
//! inside the app.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use tauri::http::{Request, Response, StatusCode, header};

use crate::sessions::Sessions;

/// Responds with a chunk of about this size; the player requests the next chunk.
const CHUNK: u64 = 4 << 20;
/// PDFs are read in full in one request.
const WHOLE: u64 = 256 << 20;

fn mime(path: &Path) -> Option<&'static str> {
    Some(match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "pdf" => "application/pdf",
        "mp4" | "m4v" | "mov" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "mp3" => "audio/mpeg",
        "m4a" | "aac" => "audio/mp4",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        "ogg" | "opus" => "audio/ogg",
        _ => return None,
    })
}

fn empty(status: StatusCode) -> Response<Vec<u8>> {
    Response::builder().status(status).body(Vec::new()).expect("phản hồi rỗng luôn hợp lệ")
}

/// `bytes=a-b` or `bytes=a-`.
fn range(value: &str, len: u64) -> Option<(u64, u64)> {
    let (from, to) = value.strip_prefix("bytes=")?.split_once('-')?;
    let from: u64 = from.parse().ok()?;
    let to = if to.is_empty() { u64::MAX } else { to.parse().ok()? };
    let last = to.min(len.checked_sub(1)?).min(from.saturating_add(CHUNK - 1));
    (from <= last).then_some((from, last))
}

/// Response for `/<session>/<id>`.
pub fn serve(sessions: &Sessions, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let mut parts = request.uri().path().trim_start_matches('/').split('/').map(|part| part.parse().ok());
    let (Some(session), Some(id)) = (parts.next().flatten(), parts.next().flatten()) else {
        return empty(StatusCode::NOT_FOUND);
    };
    let Ok(path) = sessions.shell_path(session, id) else { return empty(StatusCode::NOT_FOUND) };
    respond(&path, request.headers().get(header::RANGE).and_then(|v| v.to_str().ok()))
}

fn respond(path: &Path, asked: Option<&str>) -> Response<Vec<u8>> {
    let Some(mime) = mime(path) else { return empty(StatusCode::NOT_FOUND) };
    let Ok(mut file) = File::open(sfe_core::path::exact(path)) else { return empty(StatusCode::NOT_FOUND) };
    let Ok(len) = file.metadata().map(|m| m.len()) else { return empty(StatusCode::NOT_FOUND) };
    let part = match asked {
        Some(value) => match range(value, len) {
            Some(part) => Some(part),
            None => return empty(StatusCode::RANGE_NOT_SATISFIABLE),
        },
        None if len > WHOLE => return empty(StatusCode::PAYLOAD_TOO_LARGE),
        None => None,
    };
    let (from, size) = part.map_or((0, len), |(from, last)| (from, last - from + 1));
    let mut body = Vec::new();
    if file.seek(SeekFrom::Start(from)).is_err() || file.take(size).read_to_end(&mut body).is_err() {
        return empty(StatusCode::INTERNAL_SERVER_ERROR);
    }
    let mut response = Response::builder()
        .header(header::CONTENT_TYPE, mime)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::ACCEPT_RANGES, "bytes");
    if let Some((from, last)) = part {
        response = response.status(StatusCode::PARTIAL_CONTENT).header(header::CONTENT_RANGE, format!("bytes {from}-{last}/{len}"));
    }
    response.body(body).expect("tiêu đề phản hồi hợp lệ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_ranges_of_media_only() {
        let d = tempfile::tempdir().unwrap();
        let (video, page) = (d.path().join("a.mp4"), d.path().join("a.html"));
        std::fs::write(&video, "0123456789").unwrap();
        std::fs::write(&page, "<script>").unwrap();
        let part = respond(&video, Some("bytes=2-4"));
        assert_eq!((part.status(), part.body().as_slice()), (StatusCode::PARTIAL_CONTENT, &b"234"[..]));
        assert_eq!(part.headers()[header::CONTENT_RANGE], "bytes 2-4/10");
        assert_eq!(respond(&video, Some("bytes=8-")).body(), b"89");
        assert_eq!(respond(&video, None).body().len(), 10);
        assert_eq!(respond(&video, Some("bytes=10-")).status(), StatusCode::RANGE_NOT_SATISFIABLE);
        assert_eq!(respond(&page, None).status(), StatusCode::NOT_FOUND);
    }
}
