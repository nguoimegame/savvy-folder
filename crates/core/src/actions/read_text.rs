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
/// Leading chunk of the file used to guess encoding and detect binary files.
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
            // Error at the end only because the leading chunk split a character.
            Err(e) if e.error_len().is_none() => UTF_8,
            Err(_) => WINDOWS_1258,
        },
    }
}

/// Number of trailing bytes belonging to a truncated UTF-8 character.
fn incomplete_tail(bytes: &[u8]) -> usize {
    for back in 1..=bytes.len().min(3) {
        let byte = bytes[bytes.len() - back];
        if byte & 0xc0 == 0x80 {
            continue;
        }
        let needed = match byte {
            0xf0.. => 4,
            0xe0.. => 3,
            0xc0.. => 2,
            _ => 1,
        };
        return if needed > back { back } else { 0 };
    }
    0
}

/// Decode a slice read from a file. Also returns bytes consumed: any incomplete trailing character
/// is saved for the next read (`more` indicates whether more data follows).
fn decode(encoding: &'static Encoding, offset: u64, bytes: &[u8], more: bool) -> (String, usize) {
    let mut start = 0;
    let mut end = bytes.len();
    if encoding == UTF_8 {
        if offset == 0 {
            start = if bytes.starts_with(b"\xef\xbb\xbf") { 3 } else { 0 };
        } else {
            start = bytes.iter().take(3).take_while(|&&b| b & 0xc0 == 0x80).count();
        }
        if more {
            end -= incomplete_tail(&bytes[start..]);
        }
    } else if encoding == UTF_16LE || encoding == UTF_16BE {
        start = end.min(if offset == 0 { 2 } else { (offset % 2) as usize });
        end = start + ((end - start) & !1);
        // The leading half of a surrogate pair must stay with its trailing half.
        if more && end >= start + 2 {
            let pair = [bytes[end - 2], bytes[end - 1]];
            let unit = if encoding == UTF_16LE { u16::from_le_bytes(pair) } else { u16::from_be_bytes(pair) };
            if (0xd800..0xdc00).contains(&unit) {
                end -= 2;
            }
        }
    }
    let text = encoding.decode_without_bom_handling(&bytes[start..end]).0.into_owned();
    (text, if more { end } else { bytes.len() })
}

pub struct ReadText;

impl Action for ReadText {
    fn spec(&self) -> ActionSpec {
        ActionSpec {
            id: "read_text",
            title: "Đọc file chữ",
            description: "Read part of a text file. If truncated is true, call again with offset set to next_offset. Binary files and cloud-only files are refused.",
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
        // At least 4 bytes (one longest character) so every read makes forward progress.
        file.take(max_bytes.clamp(4, MAX_BYTES).into()).read_to_end(&mut bytes).map_err(failed)?;
        let size = meta.len();
        let more = offset.saturating_add(bytes.len() as u64) < size;
        let (text, used) = decode(encoding, offset, &bytes, more);
        let next_offset = offset.saturating_add(used as u64);
        Ok(json!({ "text": text, "size": size, "truncated": next_offset < size, "next_offset": next_offset }))
    }
}
