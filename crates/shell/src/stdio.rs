//! Helper process side: reads requests from stdin and replies on stdout, one JSON line each.

use std::io::{BufRead, Write};

use serde::Serialize;
use serde::de::DeserializeOwned;
use sfe_core::error::{ErrorCode, SfeError};

/// The single request for one-shot modes.
pub(crate) fn request<T: DeserializeOwned>() -> Result<T, SfeError> {
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line).map_err(|e| SfeError::from_io(&e))?;
    parse(&line)
}

pub(crate) fn parse<T: DeserializeOwned>(line: &str) -> Result<T, SfeError> {
    serde_json::from_str(line).map_err(|e| SfeError::new(ErrorCode::Invalid, e.to_string()))
}

/// Sends each result immediately. An error means the app closed and nobody is listening.
pub(crate) fn reply(value: &impl Serialize) -> std::io::Result<()> {
    let mut out = std::io::stdout().lock();
    serde_json::to_writer(&mut out, value)?;
    out.write_all(b"\n")?;
    out.flush()
}
