//! Running programs, and Windows efficiency mode (EcoQoS) for the ones in the background.

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, HWND, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{
    CreateMutexW, GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
    ProcessPowerThrottling, QueryFullProcessImageNameW, SetProcessInformation, WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetForegroundWindow, GetWindowThreadProcessId};
use windows::core::{PCWSTR, PWSTR, w};

use crate::wide::{decode, decode_z, encode_z};

/// The start time tells apart two processes that were given the same number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProcessId {
    pub pid: u32,
    started: u64,
}

#[derive(Debug, Clone)]
pub struct Process {
    pub id: ProcessId,
    pub exe: PathBuf,
    /// Processor time used so far, in units of 100 ns.
    pub busy: u64,
    /// Memory not shared with other processes.
    pub bytes: u64,
}

struct Open(HANDLE);

impl Drop for Open {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn ticks(time: FILETIME) -> u64 {
    u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime)
}

impl Open {
    /// `None` for processes of other users, elevated ones, and protected ones.
    fn new(pid: u32) -> Option<Open> {
        unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_INFORMATION, false, pid) }.ok().map(Open)
    }

    /// Opens only if the number still belongs to the same process.
    fn same(id: ProcessId) -> Option<Open> {
        Open::new(id.pid).filter(|open| open.times().is_some_and(|(started, _)| started == id.started))
    }

    /// Start time and processor time used.
    fn times(&self) -> Option<(u64, u64)> {
        let [mut started, mut ended, mut kernel, mut user] = [FILETIME::default(); 4];
        unsafe { GetProcessTimes(self.0, &mut started, &mut ended, &mut kernel, &mut user) }.ok()?;
        Some((ticks(started), ticks(kernel) + ticks(user)))
    }

    fn exe(&self) -> Option<PathBuf> {
        let mut path = vec![0u16; 32_768];
        let mut len = path.len() as u32;
        unsafe { QueryFullProcessImageNameW(self.0, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut len) }.ok()?;
        Some(decode(&path[..len as usize]))
    }

    fn bytes(&self) -> u64 {
        let mut memory = PROCESS_MEMORY_COUNTERS_EX::default();
        let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let read = unsafe { K32GetProcessMemoryInfo(self.0, (&raw mut memory).cast::<PROCESS_MEMORY_COUNTERS>(), size) };
        if read.as_bool() { memory.PrivateUsage.min(memory.WorkingSetSize) as u64 } else { 0 }
    }

    fn set_efficient(&self, on: bool) -> bool {
        let state = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            // With no control bits, Windows goes back to deciding on its own.
            ControlMask: if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
            StateMask: if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
        };
        let size = size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32;
        unsafe { SetProcessInformation(self.0, ProcessPowerThrottling, (&raw const state).cast(), size) }.is_ok()
    }
}

/// Number and exe name of every process on the machine.
fn snapshot() -> Vec<(u32, String)> {
    let mut found = Vec::new();
    unsafe {
        let Ok(all) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return found };
        let all = Open(all);
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(all.0, &mut entry).is_ok();
        while more {
            found.push((entry.th32ProcessID, decode_z(&entry.szExeFile).to_string_lossy().into_owned()));
            more = Process32NextW(all.0, &mut entry).is_ok();
        }
    }
    found
}

/// Whether a program with this exe name is running.
pub fn is_running(exe: &str) -> bool {
    snapshot().iter().any(|(_, name)| name.eq_ignore_ascii_case(exe))
}

fn session_of(pid: u32) -> Option<u32> {
    let mut session = 0;
    unsafe { ProcessIdToSessionId(pid, &mut session) }.ok().map(|()| session)
}

/// Processes of the signed-in user that this app is allowed to change.
pub fn own_processes() -> Vec<Process> {
    let session = session_of(std::process::id());
    snapshot()
        .into_iter()
        .filter(|(pid, _)| session_of(*pid) == session)
        .filter_map(|(pid, _)| {
            let open = Open::new(pid)?;
            let (started, busy) = open.times()?;
            Some(Process { id: ProcessId { pid, started }, exe: open.exe()?, busy, bytes: open.bytes() })
        })
        .collect()
}

/// Program whose window is in front.
pub fn front_exe() -> Option<PathBuf> {
    let owner = |window: HWND| {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
        pid
    };
    let window = unsafe { GetForegroundWindow() };
    if window.is_invalid() {
        return None;
    }
    // Store apps sit inside a frame that belongs to a Windows process.
    let inner = unsafe { FindWindowExW(Some(window), None, w!("Windows.UI.Core.CoreWindow"), PCWSTR::null()) };
    let pid = owner(inner.unwrap_or(window));
    let open = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok().map(Open)?;
    open.exe()
}

/// Puts a process in efficiency mode. Returns `false` if Windows refuses.
///
/// Its priority is left alone, unlike in Task Manager: processes it starts would inherit the low
/// priority and keep it, so a game opened by a sleeping launcher would stay slow.
pub fn sleep(id: ProcessId) -> bool {
    Open::same(id).is_some_and(|open| open.set_efficient(true))
}

/// Undoes `sleep`. Does nothing if the process has ended.
pub fn wake(id: ProcessId) {
    if let Some(open) = Open::same(id) {
        open.set_efficient(false);
    }
}

/// Name a program gives itself in its version information, such as "Google Chrome".
pub fn program_name(exe: &Path) -> Option<String> {
    let path = encode_z(exe);
    let size = unsafe { GetFileVersionInfoSizeW(PCWSTR(path.as_ptr()), None) };
    if size == 0 {
        return None;
    }
    let mut info = vec![0u8; size as usize];
    unsafe { GetFileVersionInfoW(PCWSTR(path.as_ptr()), None, size, info.as_mut_ptr().cast()) }.ok()?;
    let ask = |what: &str| {
        let what = encode_z(Path::new(what));
        let mut at = std::ptr::null_mut();
        let mut len = 0;
        let found = unsafe { VerQueryValueW(info.as_ptr().cast(), PCWSTR(what.as_ptr()), &mut at, &mut len) };
        (found.as_bool() && !at.is_null() && len > 0).then_some((at.cast::<u16>().cast_const(), len as usize))
    };
    // Two 16-bit numbers: language and code page. The length is in bytes here, in characters below.
    let (table, _) = ask(r"\VarFileInfo\Translation").filter(|(_, bytes)| *bytes >= 4)?;
    let (language, page) = unsafe { (table.read_unaligned(), table.add(1).read_unaligned()) };
    let (text, len) = ask(&format!(r"\StringFileInfo\{language:04x}{page:04x}\FileDescription"))?;
    let text: Vec<u16> = (0..len).map(|i| unsafe { text.add(i).read_unaligned() }).collect();
    Some(decode_z(&text).to_string_lossy().trim().to_string()).filter(|name| !name.is_empty())
}

/// Held by one process of the app at a time, until that process ends.
pub struct OnlyOne(HANDLE);

impl OnlyOne {
    pub fn new(name: &str) -> Option<OnlyOne> {
        let name = encode_z(Path::new(name));
        unsafe { CreateMutexW(None, false, PCWSTR(name.as_ptr())) }.ok().map(OnlyOne)
    }

    /// Takes the turn if it is free. Always call from the same thread, which then owns it.
    pub fn take(&self) -> bool {
        let got = unsafe { WaitForSingleObject(self.0, 0) };
        got == WAIT_OBJECT_0 || got == WAIT_ABANDONED
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::os::windows::process::CommandExt;
    use std::process::{Child, Command, Stdio};
    use std::time::Duration;
    use windows::Win32::System::Threading::{CREATE_NO_WINDOW, GetProcessInformation};

    struct Waiting(Child);

    impl Waiting {
        fn new() -> Waiting {
            // Waits on its own input forever without using the processor.
            let mut command = Command::new("cmd");
            command.arg("/k").stdin(Stdio::piped()).stdout(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0);
            Waiting(command.spawn().unwrap())
        }

        fn find(&self) -> Process {
            own_processes().into_iter().find(|p| p.id.pid == self.0.id()).unwrap()
        }
    }

    impl Drop for Waiting {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    fn efficient(pid: u32) -> bool {
        let mut state = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ..Default::default() };
        let size = size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32;
        unsafe { GetProcessInformation(Open::new(pid).unwrap().0, ProcessPowerThrottling, (&raw mut state).cast(), size) }.unwrap();
        state.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED != 0
    }

    #[test]
    fn sleeping_is_undone_and_not_passed_on() {
        let mut parent = Waiting::new();
        let process = parent.find();
        assert!(process.exe.ends_with("cmd.exe") && !efficient(process.id.pid), "{process:?}");
        assert!(sleep(process.id) && efficient(process.id.pid));

        let known: Vec<ProcessId> = own_processes().iter().map(|p| p.id).collect();
        parent.0.stdin.as_mut().unwrap().write_all(b"ping -n 20 127.0.0.1\r\n").unwrap();
        let child = (0..100).find_map(|_| {
            std::thread::sleep(Duration::from_millis(50));
            own_processes().into_iter().find(|p| !known.contains(&p.id) && p.exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case("ping.exe")))
        });
        let child = child.unwrap().id;
        let passed_on = efficient(child.pid);
        let _ = Command::new("taskkill").args(["/f", "/pid", &child.pid.to_string()]).output();
        assert!(!passed_on);

        wake(process.id);
        assert!(!efficient(process.id.pid));
    }

    #[test]
    fn another_process_with_the_same_number_is_left_alone() {
        let child = Waiting::new();
        let id = child.find().id;
        assert!(!sleep(ProcessId { started: id.started + 1, ..id }) && !efficient(id.pid));
    }

    #[test]
    fn programs_are_named_by_their_version_information() {
        let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
        assert!(program_name(&windows.join("explorer.exe")).is_some());
        assert_eq!(program_name(Path::new(r"C:\khong co.exe")), None);
        assert!(!is_running("khong co chuong trinh nay.exe"));
    }
}
