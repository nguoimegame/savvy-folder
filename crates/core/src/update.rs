//! Compare the app version against the latest release listed on the website.

use serde::Deserialize;

#[derive(Deserialize)]
struct Latest {
    version: String,
}

/// Only accepts `1.2.3` format, since this string is shown to the user.
fn parts(version: &str) -> Option<[u32; 3]> {
    let numbers: Vec<u32> = version
        .split('.')
        .map(|n| if n.bytes().all(|b| b.is_ascii_digit()) { n.parse().ok() } else { None })
        .collect::<Option<_>>()?;
    numbers.try_into().ok()
}

/// Release from `latest.json` if newer than `current`; `Err` if malformed.
pub fn newer(json: &[u8], current: &str) -> Result<Option<String>, &'static str> {
    const WRONG: &str = "latest.json không đúng dạng.";
    let latest: Latest = serde_json::from_slice(json).map_err(|_| WRONG)?;
    let found = parts(&latest.version).ok_or(WRONG)?;
    let now = parts(current).ok_or(WRONG)?;
    Ok((found > now).then(|| found.map(|n| n.to_string()).join(".")))
}
