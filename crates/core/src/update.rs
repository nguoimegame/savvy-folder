//! So phiên bản app với bản mới nhất ghi trên trang.

use serde::Deserialize;

#[derive(Deserialize)]
struct Latest {
    version: String,
}

/// Chỉ nhận dạng `1.2.3`, vì chuỗi này sẽ hiện cho người dùng.
fn parts(version: &str) -> Option<[u32; 3]> {
    let numbers: Vec<u32> = version
        .split('.')
        .map(|n| if n.bytes().all(|b| b.is_ascii_digit()) { n.parse().ok() } else { None })
        .collect::<Option<_>>()?;
    numbers.try_into().ok()
}

/// Bản trong `latest.json` khi nó mới hơn `current`; `Err` khi nội dung sai dạng.
pub fn newer(json: &[u8], current: &str) -> Result<Option<String>, &'static str> {
    const WRONG: &str = "latest.json không đúng dạng.";
    let latest: Latest = serde_json::from_slice(json).map_err(|_| WRONG)?;
    let found = parts(&latest.version).ok_or(WRONG)?;
    let now = parts(current).ok_or(WRONG)?;
    Ok((found > now).then(|| found.map(|n| n.to_string()).join(".")))
}
