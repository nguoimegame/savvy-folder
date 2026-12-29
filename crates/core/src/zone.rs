//! File tải từ đâu: trình duyệt ghi vào luồng `Zone.Identifier` đi kèm file trên NTFS.

use std::path::Path;

use serde::Serialize;

use crate::attributes::is_cloud_only_at;
use crate::path::exact;

/// Luồng này chỉ vài dòng; dài hơn thế là thứ gì khác.
const LIMIT: u64 = 16 * 1024;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Source {
    pub url: String,
    pub referrer: String,
}

/// Tên máy chủ, viết thường, bỏ `www.`; `None` nếu không phải địa chỉ web.
pub fn site(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    if !["http", "https", "ftp"].iter().any(|s| scheme.eq_ignore_ascii_case(s)) {
        return None;
    }
    let authority = rest.split(['/', '?', '#', '\\']).next()?;
    // Phần trước `@` là tên đăng nhập, dễ giả dạng tên trang.
    let host = authority.rsplit('@').next()?;
    let host = match host.strip_prefix('[') {
        Some(ipv6) => ipv6.split(']').next()?,
        None => host.split(':').next()?,
    };
    let host = host.trim_end_matches('.').to_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    (!host.is_empty()).then(|| host.to_string())
}

pub fn parse(text: &str) -> Option<Source> {
    let value = |key: &str| {
        text.lines()
            .find_map(|line| line.trim().strip_prefix(key)?.strip_prefix('='))
            .filter(|url| site(url).is_some())
            .unwrap_or_default()
            .to_string()
    };
    let found = Source { url: value("HostUrl"), referrer: value("ReferrerUrl") };
    (found != Source::default()).then_some(found)
}

/// File chỉ có trên mây thì không mở, kẻo bị tải về.
pub fn source_of(path: &Path) -> Option<Source> {
    use std::io::Read;
    if is_cloud_only_at(path) {
        return None;
    }
    let mut stream = exact(path).into_os_string();
    stream.push(":Zone.Identifier");
    let mut bytes = Vec::new();
    std::fs::File::open(stream).ok()?.take(LIMIT).read_to_end(&mut bytes).ok()?;
    parse(&String::from_utf8_lossy(&bytes))
}

/// Tên miền người dùng gõ, có hay không `https://`, đường dẫn, cổng; `None` khi không còn gì.
pub fn wanted_site(typed: &str) -> Option<String> {
    let typed = typed.trim();
    if typed.contains("://") { site(typed) } else { site(&format!("https://{typed}")) }
}

/// Tải từ `wanted` hay một tên miền con của nó, tính cả trang đã dẫn tới.
pub fn comes_from(source: &Source, wanted: &str) -> bool {
    let Some(wanted) = wanted_site(wanted) else { return false };
    [&source.url, &source.referrer]
        .into_iter()
        .filter_map(|url| site(url))
        .any(|host| host == wanted || host.strip_suffix(&wanted).is_some_and(|head| head.ends_with('.')))
}
