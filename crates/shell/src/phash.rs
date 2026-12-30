//! Computes image fingerprints: downscales to 9x8 and compares brightness, printing one line per
//! image.

use sfe_core::similar::{Print, dhash};
use sfe_shell::Hashed;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

use crate::{gray, stdio};

fn print_of(path: &[u16]) -> Option<Print> {
    let gray = gray::read(path, |_, _| (9, 8)).ok()??;
    let pixels: &[u8; 72] = gray.pixels.as_slice().try_into().ok()?;
    Some(Print { hash: dhash(pixels), width: gray.width, height: gray.height })
}

pub fn run() {
    let Ok(images) = stdio::request::<Vec<Vec<u16>>>() else { return };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    for path in images {
        let print = print_of(&path);
        stdio::reply(&Hashed { path, print }).ok();
    }
}
