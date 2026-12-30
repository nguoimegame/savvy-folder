//! Compare the app version against the latest release listed on the website.

use serde::Deserialize;

#[derive(Deserialize)]
struct Latest {
    version: String,
    #[serde(default)]
    sha256: Option<String>,
}

/// A release newer than the running app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    /// Lowercase SHA-256 of the installer. Without it the installer cannot be verified, so the app
    /// only points to the website.
    pub sha256: Option<String>,
}

impl Release {
    /// Installer address. Built from the checked version number, never taken from the network.
    pub fn url(&self) -> String {
        let v = &self.version;
        format!("https://github.com/nguoimegame/savvy-folder/releases/download/savvyfolder-{v}/SavvyFolder-{v}-setup.exe")
    }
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
pub fn newer(json: &[u8], current: &str) -> Result<Option<Release>, &'static str> {
    const WRONG: &str = "latest.json không đúng dạng.";
    let latest: Latest = serde_json::from_slice(json).map_err(|_| WRONG)?;
    let found = parts(&latest.version).ok_or(WRONG)?;
    let now = parts(current).ok_or(WRONG)?;
    let sha256 = latest.sha256.map(|sha| sha.to_ascii_lowercase()).filter(|sha| sha.len() == 64 && sha.bytes().all(|b| b.is_ascii_hexdigit()));
    Ok((found > now).then(|| Release { version: found.map(|n| n.to_string()).join("."), sha256 }))
}
