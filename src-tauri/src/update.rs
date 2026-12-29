//! Hỏi trang của app xem có bản mới không. Chỉ chạy khi người dùng bật trong Cài đặt.

use std::io::Read;
use std::process::Command;
use std::time::Duration;

use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::update::newer;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::support::blocking;

const HOME: &str = "https://savvyfolder.com/";

/// Chỉ HTTPS, dùng chứng chỉ của Windows, không theo chuyển hướng, không gửi tham số nào.
fn fetch(url: &str) -> Result<Vec<u8>, SfeError> {
    let failed = |e: &dyn std::fmt::Display| SfeError::new(ErrorCode::Io, e.to_string());
    let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .user_agent("SavvyFolder")
        .tls_config(tls)
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .into();
    let mut response = agent.get(url).call().map_err(|e| failed(&e))?;
    let mut bytes = Vec::new();
    response.body_mut().as_reader().take(4096).read_to_end(&mut bytes).map_err(|e| failed(&e))?;
    Ok(bytes)
}

/// Số phiên bản mới hơn bản đang chạy, nếu có.
#[tauri::command]
pub async fn newer_version() -> Result<Option<String>, SfeError> {
    blocking(|| {
        let json = fetch(&format!("{HOME}latest.json"))?;
        newer(&json, env!("CARGO_PKG_VERSION")).map_err(|e| SfeError::new(ErrorCode::Invalid, e))
    })
    .await
}

/// Mở trang của app trong trình duyệt. Địa chỉ cố định, giao diện không chọn được.
#[tauri::command(async)]
pub fn open_home_page() -> Result<(), SfeError> {
    Command::new("explorer.exe").arg(HOME).spawn().map(drop).map_err(|e| SfeError::from_io(&e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_http_is_refused() {
        assert!(fetch("http://127.0.0.1:9/latest.json").is_err());
    }

    /// Cần mạng: `cargo test -p savvyfolder update -- --ignored`.
    #[test]
    #[ignore]
    fn the_site_answers_over_https() {
        assert!(!fetch(HOME).unwrap().is_empty());
    }
}
