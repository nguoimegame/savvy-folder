//! Đường dẫn đi qua JSON dưới dạng mã UTF-16: serde từ chối tên không phải Unicode.

use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

fn units(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().collect()
}

fn path(units: Vec<u16>) -> PathBuf {
    PathBuf::from(OsString::from_wide(&units))
}

pub fn serialize<S: Serializer>(value: &Path, to: S) -> Result<S::Ok, S::Error> {
    units(value).serialize(to)
}

pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<PathBuf, D::Error> {
    Vec::<u16>::deserialize(from).map(path)
}

pub mod list {
    use super::*;

    pub fn serialize<S: Serializer>(value: &[PathBuf], to: S) -> Result<S::Ok, S::Error> {
        value.iter().map(|p| units(p)).collect::<Vec<_>>().serialize(to)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<PathBuf>, D::Error> {
        Vec::<Vec<u16>>::deserialize(from).map(|all| all.into_iter().map(path).collect())
    }
}

pub mod opt {
    use super::*;

    pub fn serialize<S: Serializer>(value: &Option<PathBuf>, to: S) -> Result<S::Ok, S::Error> {
        value.as_deref().map(units).serialize(to)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Option<PathBuf>, D::Error> {
        Option::<Vec<u16>>::deserialize(from).map(|w| w.map(path))
    }
}
