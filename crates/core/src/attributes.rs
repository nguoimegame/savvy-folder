//! Windows file attribute flags and the rules for interpreting them. Shared across all tree walks.

use std::fs::Metadata;
use std::os::windows::fs::MetadataExt;
use std::path::Path;

pub(crate) const ATTR_HIDDEN: u32 = 0x2;
pub(crate) const ATTR_SYSTEM: u32 = 0x4;
pub(crate) const ATTR_DIRECTORY: u32 = 0x10;
pub(crate) const ATTR_REPARSE_POINT: u32 = 0x400;
pub(crate) const ATTR_PINNED: u32 = 0x0008_0000;
pub(crate) const ATTR_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;

/// Online-only cloud file: reading its contents causes Windows to download it automatically.
pub fn is_cloud_only(attributes: u32) -> bool {
    attributes & ATTR_RECALL_ON_DATA_ACCESS != 0
}

/// Like `is_cloud_only`, for a path. Unreadable items are treated as not online-only.
pub fn is_cloud_only_at(path: &Path) -> bool {
    crate::path::exact(path).symlink_metadata().is_ok_and(|meta| is_cloud_only(meta.file_attributes()))
}

pub fn is_hidden(attributes: u32) -> bool {
    attributes & ATTR_HIDDEN != 0
}

pub fn is_hidden_or_system(attributes: u32) -> bool {
    attributes & (ATTR_HIDDEN | ATTR_SYSTEM) != 0
}

/// Items skipped by suggestion, comparison, and photo roundup scans: hidden, system, or
/// online-only.
pub fn is_off_limits(attributes: u32) -> bool {
    is_hidden_or_system(attributes) || is_cloud_only(attributes)
}

/// Junction or symlink: following it would leave the active tree.
pub fn is_link(meta: &Metadata) -> bool {
    meta.file_type().is_symlink() || meta.is_dir() && meta.file_attributes() & ATTR_REPARSE_POINT != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_skip_hidden_system_and_cloud_items() {
        assert!(!is_off_limits(0));
        for attributes in [ATTR_HIDDEN, ATTR_SYSTEM, ATTR_RECALL_ON_DATA_ACCESS] {
            assert!(is_off_limits(attributes));
        }
    }

    #[test]
    fn hidden_is_not_the_same_as_cloud_only() {
        assert!(is_hidden_or_system(ATTR_HIDDEN) && is_hidden_or_system(ATTR_SYSTEM));
        assert!(!is_hidden_or_system(0) && !is_hidden_or_system(ATTR_RECALL_ON_DATA_ACCESS));
        assert!(is_cloud_only(ATTR_RECALL_ON_DATA_ACCESS) && !is_cloud_only(ATTR_HIDDEN));
    }
}
