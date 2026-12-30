//! Sleeping background apps and startup apps. Sleeping apps run in Windows efficiency mode until
//! they come to the front, are taken off the list, or this app exits.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use serde::Serialize;
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::path::key;
use sfe_core::settings::{data_dir, load_settings};
use sfe_core::sync::lock;
use sfe_shell::{OnlyOne, Process, ProcessId, StartupApp};

use crate::support::{app_exe, blocking, change_settings};

/// How long after an app comes to the front it may stay slow.
const TICK: Duration = Duration::from_secs(1);
/// Listing every process costs more than checking the front window, so do it less often.
const LISTED_EVERY: u32 = 5;
/// Time between two readings of processor use.
const SAMPLED: Duration = Duration::from_secs(1);

#[derive(Default)]
struct Held {
    /// Each process with the program it runs.
    asleep: HashMap<ProcessId, String>,
    /// The app is exiting: put nothing else to sleep.
    ended: bool,
}

#[derive(Default)]
pub struct Sleepers(Mutex<Held>);

impl Sleepers {
    /// Wakes what should be awake, then puts to sleep the rest of `wanted` found in `processes`.
    fn settle(&self, wanted: &HashSet<String>, front: Option<&str>, processes: Option<&[Process]>) {
        let mut held = lock(&self.0);
        let sleeps = |app: &str| wanted.contains(app) && front != Some(app);
        held.asleep.retain(|id, app| {
            let stays = sleeps(app);
            if !stays {
                sfe_shell::wake(*id);
            }
            stays
        });
        let Some(processes) = processes.filter(|_| !held.ended) else { return };
        let running: HashSet<ProcessId> = processes.iter().map(|p| p.id).collect();
        held.asleep.retain(|id, _| running.contains(id));
        for process in processes {
            let app = key(&process.exe);
            if !sleeps(&app) || held.asleep.contains_key(&process.id) {
                continue;
            }
            if sfe_shell::sleep(process.id) {
                held.asleep.insert(process.id, app);
            }
        }
    }

    /// Wakes everything. Called when the app exits, since nobody would be left to do it.
    pub fn end(&self) {
        let mut held = lock(&self.0);
        held.ended = true;
        for (id, _) in held.asleep.drain() {
            sfe_shell::wake(id);
        }
    }
}

/// Apps to keep asleep, re-read only when the settings file changes: another window is another
/// process and may have changed it.
#[derive(Default)]
struct Wanted {
    read: Option<SystemTime>,
    apps: HashSet<String>,
}

impl Wanted {
    fn refresh(&mut self) -> bool {
        let changed = std::fs::metadata(data_dir().join("settings.json")).and_then(|meta| meta.modified()).ok();
        if changed == self.read {
            return false;
        }
        self.read = changed;
        let apps: HashSet<String> = load_settings(&data_dir()).sleepers.iter().map(|exe| key(exe)).collect();
        let differs = apps != self.apps;
        self.apps = apps;
        differs
    }
}

pub fn start(sleepers: Arc<Sleepers>) {
    std::thread::spawn(move || {
        // Each window is a process of its own; only one of them manages sleeping apps. Test
        // instances with their own data folder do not compete with the real one.
        let name = format!("Local\\SavvyFolder sleepers {}", key(&data_dir()).replace('\\', "/"));
        let Some(turn) = OnlyOne::new(&name) else { return };
        let mut mine = false;
        let mut wanted = Wanted::default();
        let mut front = None;
        for tick in 0u32.. {
            std::thread::sleep(TICK);
            let edited = wanted.refresh();
            if wanted.apps.is_empty() && !edited {
                continue;
            }
            mine = mine || turn.take();
            if !mine {
                continue;
            }
            let now = sfe_shell::front_exe().map(|exe| key(&exe));
            let moved = now != front;
            front = now;
            if edited || moved || tick.is_multiple_of(LISTED_EVERY) {
                sleepers.settle(&wanted.apps, front.as_deref(), Some(&sfe_shell::own_processes()));
            }
        }
    });
}

#[derive(Serialize)]
pub struct BackgroundApp {
    exe: String,
    name: String,
    bytes: u64,
    /// Share of the whole processor, 0 to 100.
    cpu: f64,
    sleeping: bool,
}

#[derive(Serialize)]
pub struct PerformanceView {
    apps: Vec<BackgroundApp>,
    startup: Vec<StartupApp>,
}

const SELF: [&str; 3] = ["savvyfolder.exe", "sfe-shell-host.exe", "sfe.exe"];

/// Windows itself, this app (also when installed elsewhere), and the web engine many apps share (this one included) stay awake.
fn may_sleep(exe: &Path, windows: &str, own: &str) -> bool {
    let at = key(exe);
    let inside = |folder: &str| at.strip_prefix(folder).is_some_and(|rest| rest.starts_with('\\'));
    !inside(windows) && !inside(own) && exe.file_name().is_some_and(|name| !SELF.iter().chain(&["msedgewebview2.exe"]).any(|other| name.eq_ignore_ascii_case(other)))
}

fn protected() -> Result<(String, String), SfeError> {
    let windows = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    Ok((key(&windows), key(app_exe()?.parent().unwrap_or(Path::new("")))))
}

fn label(exe: &Path) -> String {
    sfe_shell::program_name(exe).unwrap_or_else(|| exe.file_stem().unwrap_or_default().to_string_lossy().into_owned())
}

/// One row per program, busiest first, from two readings `elapsed` apart.
fn rows(before: &[Process], after: Vec<Process>, elapsed: Duration, sleepers: &[PathBuf], allowed: impl Fn(&Path) -> bool) -> Vec<BackgroundApp> {
    let cores = std::thread::available_parallelism().map_or(1, usize::from) as f64;
    let whole = elapsed.as_nanos() as f64 / 100.0 * cores;
    let earlier: HashMap<ProcessId, u64> = before.iter().map(|p| (p.id, p.busy)).collect();
    let mut apps: HashMap<String, (PathBuf, u64, u64)> = HashMap::new();
    for process in after.into_iter().filter(|p| allowed(&p.exe)) {
        let used = earlier.get(&process.id).map_or(0, |busy| process.busy.saturating_sub(*busy));
        let app = apps.entry(key(&process.exe)).or_insert((process.exe, 0, 0));
        app.1 += process.bytes;
        app.2 += used;
    }
    // Apps on the list that are not running, so they can still be taken off.
    for exe in sleepers {
        apps.entry(key(exe)).or_insert_with(|| (exe.clone(), 0, 0));
    }
    let asleep: HashSet<String> = sleepers.iter().map(|exe| key(exe)).collect();
    let mut rows: Vec<BackgroundApp> = apps
        .into_iter()
        .map(|(at, (exe, bytes, used))| BackgroundApp {
            name: label(&exe),
            exe: exe.to_string_lossy().into_owned(),
            bytes,
            cpu: (used as f64 / whole * 100.0).min(100.0),
            sleeping: asleep.contains(&at),
        })
        .collect();
    // Below one percent the reading is mostly noise, so memory decides.
    rows.sort_by(|a, b| b.cpu.round().total_cmp(&a.cpu.round()).then(b.bytes.cmp(&a.bytes)));
    rows
}

#[tauri::command]
pub async fn performance_look() -> Result<PerformanceView, SfeError> {
    blocking(|| {
        let (windows, own) = protected()?;
        let before = sfe_shell::own_processes();
        let from = Instant::now();
        std::thread::sleep(SAMPLED);
        let after = sfe_shell::own_processes();
        let elapsed = from.elapsed();
        let sleepers = load_settings(&data_dir()).sleepers;
        Ok(PerformanceView { apps: rows(&before, after, elapsed, &sleepers, |exe| may_sleep(exe, &windows, &own)), startup: sfe_shell::startup_apps() })
    })
    .await
}

/// Adds or removes a program from the sleeping list. The background thread applies it within a
/// second.
#[tauri::command]
pub async fn set_app_sleeping(exe: String, on: bool) -> Result<(), SfeError> {
    blocking(move || {
        let exe = PathBuf::from(exe);
        let (windows, own) = protected()?;
        if on && !(exe.is_absolute() && may_sleep(&exe, &windows, &own)) {
            return Err(SfeError::new(ErrorCode::Invalid, "Không cho ngủ được ứng dụng này."));
        }
        change_settings(|settings| {
            settings.sleepers.retain(|other| key(other) != key(&exe));
            if on {
                settings.sleepers.push(exe);
            }
        })
    })
    .await
}

#[tauri::command]
pub async fn set_startup_app(id: String, on: bool) -> Result<(), SfeError> {
    blocking(move || sfe_shell::set_startup_app(&id, on)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Child, Command, Stdio};

    #[test]
    fn windows_this_app_and_shared_webviews_never_sleep() {
        let may = |exe: &str| may_sleep(Path::new(exe), r"c:\windows", r"c:\apps\savvyfolder");
        assert!(may(r"C:\Apps\Chat\chat.exe") && may(r"C:\WindowsApps\a.exe") && may(r"C:\Apps\SavvyFolder2\a.exe"));
        for exe in [r"C:\Windows\explorer.exe", r"c:\WINDOWS\System32\svchost.exe", r"C:\Apps\SavvyFolder\savvyfolder.exe", r"C:\x\msedgewebview2.exe", r"D:\khác\SavvyFolder.exe"] {
            assert!(!may(exe), "{exe}");
        }
    }

    struct Running(Child, #[expect(dead_code, reason = "keeps the folder until the process ends")] tempfile::TempDir);

    impl Running {
        /// A copy of `cmd.exe` under its own path, waiting for input.
        fn new() -> Running {
            let dir = tempfile::tempdir().unwrap();
            let exe = dir.path().join("ngủ thử.exe");
            std::fs::copy(Path::new(&std::env::var_os("SystemRoot").unwrap()).join(r"System32\cmd.exe"), &exe).unwrap();
            let child = Command::new(&exe).arg("/k").stdin(Stdio::piped()).stdout(Stdio::null()).spawn().unwrap();
            Running(child, dir)
        }
    }

    impl Drop for Running {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[test]
    fn listed_apps_sleep_until_they_are_in_front_unlisted_or_the_app_exits() {
        let app = Running::new();
        let mine: Vec<Process> = sfe_shell::own_processes().into_iter().filter(|p| p.id.pid == app.0.id()).collect();
        assert_eq!(mine.len(), 1);
        let name = key(&mine[0].exe);
        let wanted = HashSet::from([name.clone()]);
        let sleepers = Sleepers::default();
        let asleep = || lock(&sleepers.0).asleep.len();

        sleepers.settle(&wanted, None, Some(&mine));
        assert_eq!(asleep(), 1);
        sleepers.settle(&wanted, Some(&name), Some(&mine));
        assert_eq!(asleep(), 0);
        sleepers.settle(&wanted, None, Some(&mine));
        sleepers.settle(&HashSet::new(), None, Some(&mine));
        assert_eq!(asleep(), 0);
        sleepers.settle(&wanted, None, Some(&mine));
        sleepers.end();
        sleepers.settle(&wanted, None, Some(&mine));
        assert_eq!(asleep(), 0);
    }

    #[test]
    fn processes_of_one_program_share_a_row_and_idle_choices_stay_visible() {
        let (own, second) = (sfe_shell::own_processes(), Duration::from_secs(1));
        let one = own.iter().find(|p| p.id.pid == std::process::id()).unwrap().clone();
        let after = vec![Process { busy: one.busy + 10_000_000, bytes: 5, ..one.clone() }];
        let resting = PathBuf::from(r"C:\a\Nghỉ.exe");
        let found = rows(&[one], after, second, std::slice::from_ref(&resting), |_| true);
        assert_eq!(found.len(), 2);
        let cores = std::thread::available_parallelism().unwrap().get() as f64;
        assert!((found[0].cpu - 100.0 / cores).abs() < 0.01 && found[0].bytes == 5 && !found[0].sleeping);
        assert_eq!((found[1].name.as_str(), found[1].bytes, found[1].sleeping), ("Nghỉ", 0, true));
    }
}
