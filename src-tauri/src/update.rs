//! Check the app's website for a new version, and install it when the user asks. The check runs
//! unless turned off in Settings; the download only on a click.

use std::fs::{self, File};
use std::io::{self, Read};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde::Serialize;
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::hashes::hashes;
use sfe_core::settings::data_dir;
use sfe_core::update::{Release, newer};
use tauri::WebviewWindow;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::support::{Working, app_exe, blocking};

const HOME: &str = "https://savvyfolder.com/";

/// The installer is about 8 MB. Anything far larger is not it.
const LARGEST: u64 = 200 << 20;

/// HTTPS only, including after redirects; uses Windows certificates and sends no parameters.
fn agent(redirects: u32, timeout: Duration) -> ureq::Agent {
    let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(redirects)
        .user_agent("SavvyFolder")
        .tls_config(tls)
        .timeout_global(Some(timeout))
        .build()
        .into()
}

fn fetch(url: &str) -> Result<Vec<u8>, SfeError> {
    let failed = |e: &dyn std::fmt::Display| SfeError::new(ErrorCode::Io, e.to_string());
    let mut response = agent(0, Duration::from_secs(15)).get(url).call().map_err(|e| failed(&e))?;
    let mut bytes = Vec::new();
    response.body_mut().as_reader().take(4096).read_to_end(&mut bytes).map_err(|e| failed(&e))?;
    Ok(bytes)
}

fn latest() -> Result<Option<Release>, SfeError> {
    let json = fetch(&format!("{HOME}latest.json"))?;
    newer(&json, env!("CARGO_PKG_VERSION")).map_err(|e| SfeError::new(ErrorCode::Invalid, e))
}

/// Install folder, if this copy came from the installer. Copies unpacked from the zip or built from
/// source have no uninstaller; running the installer over them would leave a mixed folder.
fn installed_in(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?;
    dir.join("uninstall.exe").is_file().then(|| dir.to_path_buf())
}

fn downloads() -> PathBuf {
    data_dir().join("update")
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewVersion {
    version: String,
    /// The app can install it itself; otherwise the UI only links to the website.
    can_install: bool,
}

/// Version newer than the running release, if any.
#[tauri::command]
pub async fn newer_version() -> Result<Option<NewVersion>, SfeError> {
    blocking(|| {
        let found = latest()?;
        if found.is_none() {
            // Up to date: the installer from the last update is no longer needed.
            let _ = fs::remove_dir_all(downloads());
        }
        let installed = installed_in(&app_exe()?).is_some();
        Ok(found.map(|release| NewVersion { can_install: installed && release.sha256.is_some(), version: release.version }))
    })
    .await
}

/// Downloads into a fresh folder: an installer loads DLLs sitting next to it. The file is hashed
/// back from disk and deleted if it is not the published one.
fn download(url: &str, sha256: &str, dir: &Path) -> Result<PathBuf, SfeError> {
    match fs::remove_dir_all(dir) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(cannot()),
        _ => fs::create_dir_all(dir).map_err(|_| cannot())?,
    }
    let file = dir.join("setup.exe");
    // GitHub redirects to its file server.
    let mut response = agent(5, Duration::from_secs(30 * 60)).get(url).call().map_err(|_| cannot())?;
    let mut to = File::create_new(&file).map_err(|_| cannot())?;
    let copied = io::copy(&mut response.body_mut().as_reader().take(LARGEST), &mut to);
    drop(to);
    let checked = copied.and_then(|_| hashes(&file));
    match checked {
        Ok((_, sha)) if sha == sha256 => Ok(file),
        other => {
            let _ = fs::remove_dir_all(dir);
            Err(if other.is_ok() { SfeError::new(ErrorCode::Invalid, "File tải về không khớp mã SHA-256 nên đã bị xóa.") } else { cannot() })
        }
    }
}

fn cannot() -> SfeError {
    SfeError::new(ErrorCode::Io, "Không tự cập nhật được. Bạn có thể tải từ savvyfolder.com.")
}

/// Closing the app would cut these short.
fn refuse_while_working() -> Result<(), SfeError> {
    if Working::any() { Err(SfeError::new(ErrorCode::Io, "Đang có file được chép, xóa hoặc nén. Đợi xong rồi cập nhật.")) } else { Ok(()) }
}

/// Downloads the latest release, checks it, hands over to its installer and closes this window. The
/// installer waits for the app to close, replaces it and opens it again.
#[tauri::command]
pub async fn install_update(window: WebviewWindow) -> Result<(), SfeError> {
    refuse_while_working()?;
    blocking(|| {
        let dir = installed_in(&app_exe()?).ok_or_else(cannot)?;
        let release = latest().ok().flatten().ok_or_else(cannot)?;
        let setup = download(&release.url(), release.sha256.as_deref().ok_or_else(cannot)?, &downloads())?;
        // The download can take minutes; the user may have started copying since.
        refuse_while_working()?;
        // NSIS wants `/D=` last and unquoted, even with spaces.
        Command::new(setup).arg("/UPDATE").raw_arg(format!("/D={}", dir.display())).spawn().map(drop).map_err(|_| cannot())
    })
    .await?;
    window.close().map_err(|_| cannot())
}

/// Open the app's website in the browser. Fixed URL; the UI cannot choose it.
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

    #[test]
    fn only_a_copy_from_the_installer_updates_itself() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("savvyfolder.exe");
        assert_eq!(installed_in(&exe), None);
        fs::write(dir.path().join("uninstall.exe"), "").unwrap();
        assert_eq!(installed_in(&exe).as_deref(), Some(dir.path()));
    }

    /// Requires network: downloads the published 0.2.0 installer.
    #[test]
    #[ignore]
    fn only_the_published_installer_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let into = dir.path().join("update");
        let url = Release { version: "0.2.0".into(), sha256: None }.url();
        let file = download(&url, "4f0e1dff4924c3a796201e8334655982c82914be416ea84c0c27d7f508eff8e6", &into).unwrap();
        assert!(file.is_file());
        assert_eq!(download(&url, &"0".repeat(64), &into).unwrap_err().code, ErrorCode::Invalid);
        assert!(!into.exists());
        assert!(download("http://127.0.0.1:9/setup.exe", "", &into).is_err());
    }

    /// Requires network: `cargo test -p savvyfolder update -- --ignored`.
    #[test]
    #[ignore]
    fn the_site_answers_over_https() {
        assert!(!fetch(HOME).unwrap().is_empty());
    }
}
