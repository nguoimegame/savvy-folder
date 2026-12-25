use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::os::windows::fs::MetadataExt;
use std::path::PathBuf;

use encoding_rs::{Encoding, UTF_8, UTF_16BE, UTF_16LE, WINDOWS_1258};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{input, refuse_cloud, schema};
use crate::access::Caller;
use crate::action::{Action, ActionSpec, Risk};
use crate::error::{ErrorCode, SfeError};

const MAX_BYTES: u32 = 262_144;
/// Phần đầu file dùng để đoán bảng mã và nhận ra file nhị phân.
const HEAD: u64 = 8192;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Input {
    /// Absolute path of a text file.
    path: PathBuf,
    /// Byte position to start reading from.
    #[serde(default)]
    offset: u64,
    /// Maximum bytes to read (default 65536, at most 262144).
    #[serde(default = "default_max")]
    max_bytes: u32,
}

fn default_max() -> u32 {
    65_536
}

fn guess(head: &[u8]) -> &'static Encoding {
    match head {
        [0xff, 0xfe, ..] => UTF_16LE,
        [0xfe, 0xff, ..] => UTF_16BE,
        _ => match std::str::from_utf8(head) {
            Ok(_) => UTF_8,
            // Lỗi ở cuối chỉ vì phần đầu cắt ngang một chữ.
            Err(e) if e.error_len().is_none() => UTF_8,
            Err(_) => WINDOWS_1258,
        },
    }
}

/// Giải mã một đoạn cắt ra từ giữa file: bỏ chữ dở dang ở hai đầu.
fn decode(encoding: &'static Encoding, offset: u64, mut bytes: &[u8]) -> String {
    if encoding == UTF_8 {
        if offset == 0 {
            bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        } else {
            let cut = bytes.iter().take(3).take_while(|&&b| b & 0xc0 == 0x80).count();
            bytes = &bytes[cut..];
        }
        if let Err(e) = std::str::from_utf8(bytes) {
            if e.error_len().is_none() {
                bytes = &bytes[..e.valid_up_to()];
            }
        }
    } else if encoding == UTF_16LE || encoding == UTF_16BE {
        if offset == 0 {
            bytes = bytes.get(2..).unwrap_or_default();
        } else if offset % 2 == 1 {
            bytes = bytes.get(1..).unwrap_or_default();
        }
        bytes = &bytes[..bytes.len() & !1];
    }
    encoding.decode_without_bom_handling(bytes).0.into_owned()
}

pub struct ReadText;

impl Action for ReadText {
    fn spec(&self) -> ActionSpec {
        ActionSpec {
            id: "read_text",
            title: "Đọc file chữ",
            description: "Read part of a text file. If truncated is true, call again with a larger offset. Binary files and cloud-only files are refused.",
            risk: Risk::Read,
            input_schema: schema::<Input>(),
        }
    }

    fn run(&self, caller: &Caller, value: Value) -> Result<Value, SfeError> {
        let Input { path, offset, max_bytes } = input(value)?;
        let real = caller.check(&path)?;
        let failed = |e: std::io::Error| SfeError::from_io(&e);
        let meta = real.metadata().map_err(failed)?;
        if !meta.is_file() {
            return Err(SfeError::new(ErrorCode::Unsupported, "Đây không phải file."));
        }
        refuse_cloud(meta.file_attributes())?;

        let mut file = File::open(&real).map_err(failed)?;
        let mut head = Vec::new();
        (&mut file).take(HEAD).read_to_end(&mut head).map_err(failed)?;
        let encoding = guess(&head);
        if (encoding == UTF_8 || encoding == WINDOWS_1258) && head.contains(&0) {
            return Err(SfeError::new(ErrorCode::Unsupported, "File nhị phân, không đọc được dưới dạng chữ."));
        }

        file.seek(SeekFrom::Start(offset)).map_err(failed)?;
        let mut bytes = Vec::new();
        file.take(max_bytes.min(MAX_BYTES).into()).read_to_end(&mut bytes).map_err(failed)?;
        let size = meta.len();
        let truncated = offset.saturating_add(bytes.len() as u64) < size;
        Ok(json!({ "text": decode(encoding, offset, &bytes), "size": size, "truncated": truncated }))
    }
}
