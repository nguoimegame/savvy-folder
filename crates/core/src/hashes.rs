//! Checksums of a file, for comparing against hashes published by the download source.

use std::io::Read;
use std::path::Path;

use md5::Md5;
use sha2::{Digest, Sha256};

use crate::path::exact;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `(MD5, SHA-256)`, reading the file in a single pass.
pub fn hashes(path: &Path) -> std::io::Result<(String, String)> {
    let mut file = std::fs::File::open(exact(path))?;
    let (mut md5, mut sha) = (Md5::new(), Sha256::new());
    let mut buffer = vec![0; 1 << 20];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            return Ok((hex(&md5.finalize()), hex(&sha.finalize())));
        }
        md5.update(&buffer[..read]);
        sha.update(&buffer[..read]);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn known_text_has_known_hashes() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("abc.txt");
        std::fs::write(&file, "abc").unwrap();
        let (md5, sha) = super::hashes(&file).unwrap();
        assert_eq!(md5, "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(sha, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
