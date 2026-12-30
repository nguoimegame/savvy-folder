//! Measures how sharp and bright pictures are, printing one line per picture.

use sfe_core::quality::{Look, look, reduced};
use sfe_shell::Judged;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

use crate::{gray, stdio};

fn look_at(path: &[u16]) -> Option<Look> {
    let gray = gray::read(path, reduced).ok()??;
    look(&gray.pixels, reduced(gray.width, gray.height).0 as usize, gray.width, gray.height)
}

pub fn run() {
    let Ok(pictures) = stdio::request::<Vec<Vec<u16>>>() else { return };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    for path in pictures {
        let look = look_at(&path);
        stdio::reply(&Judged { path, look }).ok();
    }
}
