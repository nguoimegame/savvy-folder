//! Wait for Windows to signal a folder change. Only needs to know it changed, not the details.

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::time::Duration;

use crate::path::exact;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn FindFirstChangeNotificationW(path: *const u16, subtree: i32, filter: u32) -> *mut c_void;
    fn FindNextChangeNotification(handle: *mut c_void) -> i32;
    fn FindCloseChangeNotification(handle: *mut c_void) -> i32;
    fn WaitForSingleObject(handle: *mut c_void, ms: u32) -> u32;
}

/// File name, folder name, attributes, size, and last-write time.
const FILTER: u32 = 0x1 | 0x2 | 0x4 | 0x8 | 0x10;
const WAIT_SIGNALED: u32 = 0;
const WAIT_TIMEOUT: u32 = 0x102;

pub(crate) struct Changes(*mut c_void);

// Handle is only used by a single thread.
unsafe impl Send for Changes {}

impl Changes {
    /// `None` if notifications are unsupported here (e.g. some network drives).
    pub fn of(dir: &Path) -> Option<Self> {
        let wide: Vec<u16> = exact(dir).as_os_str().encode_wide().chain([0]).collect();
        let handle = unsafe { FindFirstChangeNotificationW(wide.as_ptr(), 0, FILTER) };
        (handle as isize != -1 && !handle.is_null()).then_some(Self(handle))
    }

    /// `Some(true)` on change, `Some(false)` on timeout, `None` if watching failed.
    pub fn wait(&mut self, timeout: Duration) -> Option<bool> {
        match unsafe { WaitForSingleObject(self.0, timeout.as_millis() as u32) } {
            // Reset immediately so changes arriving during refresh are reported on the next wait.
            WAIT_SIGNALED => (unsafe { FindNextChangeNotification(self.0) } != 0).then_some(true),
            WAIT_TIMEOUT => Some(false),
            _ => None,
        }
    }
}

impl Drop for Changes {
    fn drop(&mut self) {
        unsafe { FindCloseChangeNotification(self.0) };
    }
}
