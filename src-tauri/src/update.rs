//! Check the app's website for a new version, and install it when the user asks. The check runs
//! unless turned off in Settings; the download only on a click.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Serialize;
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::hashes::hashes;
use sfe_core::settings::data_dir;
use sfe_core::update::{Release, newer};
use tauri::{AppHandle, Manager, WebviewWindow};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::support::{Working, app_exe, blocking};
use crate::web;

const HOME: &str = "https://savvyfolder.com/";

/// The installer is about 8 MB. Anything far larger is not it.
const LARGEST: u64 = 200 << 20;

/// Set by the user while an update is downloading.
static CANCELLED: AtomicBool = AtomicBool::new(false);

/// HTTPS only, including after redirects; uses Windows certificates and sends no parameters.
fn agent(redirects: u32, timeout: Duration) -> ureq::Agent {
    let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(redirects)
        .user_agent("SavvyFolder")
        .tls_config(tls)
        .timeout_global(Some(timeout))
        // A silent connection fails long before the overall limit.
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_per_read(Some(Duration::from_secs(20)))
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

/// `None` when the data folder is unknown: it is then relative, and this folder gets deleted.
fn downloads() -> Option<PathBuf> {
    Some(data_dir()).filter(|data| data.is_absolute()).map(|data| data.join("update"))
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
        if found.is_none()
            && let Some(dir) = downloads()
        {
            // Up to date: the installer from the last update is no longer needed.
            let _ = fs::remove_dir_all(dir);
        }
        let installed = installed_in(&app_exe()?).is_some();
        Ok(found.map(|release| NewVersion { can_install: installed && release.sha256.is_some(), version: release.version }))
    })
    .await
}

/// Like `io::copy`, but stops when `cancelled`.
fn copy(from: &mut impl Read, to: &mut impl Write, cancelled: &AtomicBool) -> io::Result<()> {
    let mut buffer = vec![0; 64 << 10];
    loop {
        if cancelled.load(Ordering::SeqCst) {
            return Err(io::Error::other("cancelled"));
        }
        match from.read(&mut buffer)? {
            0 => return Ok(()),
            read => to.write_all(&buffer[..read])?,
        }
    }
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
    let copied = copy(&mut response.body_mut().as_reader().take(LARGEST), &mut to, &CANCELLED);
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

fn refuse_if_cancelled() -> Result<(), SfeError> {
    if CANCELLED.load(Ordering::SeqCst) { Err(SfeError::new(ErrorCode::Io, "Đã hủy.")) } else { Ok(()) }
}

/// Closing the app would cut these short.
fn refuse_while_working() -> Result<(), SfeError> {
    if Working::any() { Err(SfeError::new(ErrorCode::Io, "Đang có file được chép, xóa hoặc nén. Đợi xong rồi cập nhật.")) } else { Ok(()) }
}

/// Closing the app would stop a website's upload or lose an unsaved document.
fn refuse_while_browsing(app: &AppHandle, close_pages: bool) -> Result<(), SfeError> {
    let open = web::open_names(app);
    if close_pages || open.is_empty() {
        return Ok(());
    }
    Err(SfeError::new(ErrorCode::PagesOpen, format!("Cập nhật sẽ đóng các trang {} đang mở. File đang tải lên sẽ bị dừng.", open.join(", "))))
}

/// Downloads the latest release, checks it, hands over to its installer and closes this window. The
/// installer waits for the app to close, replaces it and opens it again. Open websites need the
/// user's consent, `close_pages`.
#[tauri::command]
pub async fn install_update(window: WebviewWindow, close_pages: bool) -> Result<(), SfeError> {
    refuse_while_working()?;
    let app = window.app_handle().clone();
    refuse_while_browsing(&app, close_pages)?;
    CANCELLED.store(false, Ordering::SeqCst);
    let asked = app.clone();
    blocking(move || {
        let dir = installed_in(&app_exe()?).ok_or_else(cannot)?;
        let release = latest().ok().flatten().ok_or_else(cannot)?;
        let sha256 = release.sha256.as_deref().ok_or_else(cannot)?;
        let setup = download(&release.url(), sha256, &downloads().ok_or_else(cannot)?);
        refuse_if_cancelled()?;
        let setup = setup?;
        // The download can take minutes; the user may have started copying or opened a site since.
        refuse_while_working()?;
        refuse_while_browsing(&asked, close_pages)?;
        // NSIS wants `/D=` last and unquoted, even with spaces.
        Command::new(setup).arg("/UPDATE").raw_arg(format!("/D={}", dir.display())).spawn().map(drop).map_err(|_| cannot())
    })
    .await?;
    // Their windows would keep the app running, and the installer waiting.
    web::close_all(&app);
    window.close().map_err(|_| cannot())
}

/// Stops the download; nothing has been changed yet.
#[tauri::command]
pub fn cancel_update() {
    CANCELLED.store(true, Ordering::SeqCst);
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

    #[test]
    fn a_cancelled_copy_stops() {
        let stop = AtomicBool::new(false);
        let mut to = Vec::new();
        copy(&mut &b"abc"[..], &mut to, &stop).unwrap();
        assert_eq!(to, b"abc");
        stop.store(true, Ordering::SeqCst);
        assert!(copy(&mut &b"abc"[..], &mut to, &stop).is_err());
        assert_eq!(to, b"abc");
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
