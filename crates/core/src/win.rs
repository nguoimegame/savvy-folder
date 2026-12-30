//! Constants and conversions for Windows APIs.

use std::ffi::c_void;
use std::ptr::null;

use crate::clock::unix_ms;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetLogicalDrives() -> u32;
    fn CompareStringOrdinal(a: *const u16, a_len: i32, b: *const u16, b_len: i32, ignore_case: i32) -> i32;
    fn GetCurrentThread() -> isize;
    fn SetThreadPriority(thread: isize, priority: i32) -> i32;
    fn FileTimeToSystemTime(filetime: *const u64, out: *mut SystemTime) -> i32;
    fn SystemTimeToFileTime(time: *const SystemTime, out: *mut u64) -> i32;
    fn SystemTimeToTzSpecificLocalTimeEx(zone: *const c_void, utc: *const SystemTime, local: *mut SystemTime) -> i32;
    fn TzSpecificLocalTimeToSystemTimeEx(zone: *const c_void, local: *const SystemTime, utc: *mut SystemTime) -> i32;
}

/// Windows `SYSTEMTIME`.
#[repr(C)]
#[derive(Default)]
struct SystemTime {
    year: u16,
    month: u16,
    weekday: u16,
    day: u16,
    /// Hour, minute, second, millisecond.
    clock: [u16; 4],
}

const CSTR_EQUAL: i32 = 2;
const THREAD_PRIORITY_BELOW_NORMAL: i32 = -1;

/// Whether two names match under Windows case-insensitive file name comparison.
pub(crate) fn same_name_ignoring_case(a: &[u16], b: &[u16]) -> bool {
    unsafe { CompareStringOrdinal(a.as_ptr(), a.len() as i32, b.as_ptr(), b.len() as i32, 1) == CSTR_EQUAL }
}

/// Each bit represents an available drive letter (bit 0 is A). Cheap; does not touch drives.
pub fn drive_mask() -> u32 {
    unsafe { GetLogicalDrives() }
}

/// Lower background thread priority so the UI stays responsive; ignore failures.
pub(crate) fn lower_thread_priority() {
    unsafe {
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
}

/// Local midnight for this date in Unix milliseconds, or `None` if the date is invalid.
pub(crate) fn local_midnight_ms(year: i32, month: u32, day: u32) -> Option<i64> {
    let part = |n: u32| u16::try_from(n).ok();
    let local = SystemTime {
        year: u16::try_from(year).ok()?,
        month: part(month)?,
        day: part(day)?,
        ..SystemTime::default()
    };
    let (mut utc, mut filetime) = (SystemTime::default(), 0);
    let ok = unsafe {
        // Validate the date first: timezone conversion can silently accept Feb 30.
        SystemTimeToFileTime(&local, &mut filetime) != 0
            && TzSpecificLocalTimeToSystemTimeEx(null(), &local, &mut utc) != 0
            && SystemTimeToFileTime(&utc, &mut filetime) != 0
    };
    ok.then(|| unix_ms(filetime))
}

/// Year, month, and day in local time.
pub fn local_date(ms: i64) -> (i32, u32, u32) {
    let [year, month, day, ..] = local_parts(ms);
    (i32::from(year), u32::from(month), u32::from(day))
}

/// Year, month, day, hour, minute, and second in local time.
pub(crate) fn local_parts(ms: i64) -> [u16; 6] {
    let filetime = (ms.saturating_add(11_644_473_600_000).max(0) as u64).saturating_mul(10_000);
    let (mut utc, mut local) = (SystemTime::default(), SystemTime::default());
    unsafe {
        FileTimeToSystemTime(&filetime, &mut utc);
        SystemTimeToTzSpecificLocalTimeEx(null(), &utc, &mut local);
    }
    [local.year, local.month, local.day, local.clock[0], local.clock[1], local.clock[2]]
}
