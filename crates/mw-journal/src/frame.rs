//! Segment header and frame parsing over an in-memory segment image.

use crate::crc::crc32;
use crate::error::JournalError;
use crate::record::{Record, MAX_BODY};
use crate::{HEADER_LEN, MAGIC, VERSION};
use std::path::Path;

/// Result of reading one frame.
pub(crate) enum Step {
    /// A valid record and the offset just after it.
    Record(Box<Record>, usize),
    /// Clean end of data.
    Eof,
    /// Incomplete or torn frame running to the end of the data.
    Torn(&'static str),
}

pub(crate) fn corrupt(path: &Path, offset: usize, reason: impl Into<String>) -> JournalError {
    JournalError::Corrupt {
        segment: path.to_path_buf(),
        offset: offset as u64,
        reason: reason.into(),
    }
}

/// Build the 16 byte segment header.
pub(crate) fn header(instance: u64) -> [u8; HEADER_LEN] {
    let mut h = [0u8; HEADER_LEN];
    h[..4].copy_from_slice(MAGIC);
    h[4..8].copy_from_slice(&VERSION.to_le_bytes());
    h[8..].copy_from_slice(&instance.to_le_bytes());
    h
}

/// Validate the header of a full image and check its instance.
pub(crate) fn check_header(buf: &[u8], path: &Path, instance: u64) -> Result<(), JournalError> {
    if buf.len() < HEADER_LEN || &buf[..4] != MAGIC {
        return Err(corrupt(path, 0, "bad segment magic"));
    }
    if buf[4..8] != VERSION.to_le_bytes() {
        return Err(corrupt(path, 4, "unsupported segment version"));
    }
    let found = u64::from_le_bytes(buf[8..16].try_into().unwrap());
    if found != instance {
        return Err(JournalError::InstanceMismatch {
            segment: path.to_path_buf(),
            expected: instance,
            found,
        });
    }
    Ok(())
}

/// Wrap an encoded body into `len, crc, body`.
pub(crate) fn frame(body: &[u8]) -> Vec<u8> {
    let mut f = Vec::with_capacity(8 + body.len());
    f.extend_from_slice(&(body.len() as u32).to_le_bytes());
    f.extend_from_slice(&crc32(body).to_le_bytes());
    f.extend_from_slice(body);
    f
}

/// Read the frame at `pos`. A crc mismatch is `Torn` only if the frame ends exactly at the data end.
pub(crate) fn next(buf: &[u8], pos: usize, path: &Path) -> Result<Step, JournalError> {
    if pos == buf.len() {
        return Ok(Step::Eof);
    }
    if buf.len() - pos < 8 {
        return Ok(Step::Torn("incomplete frame header"));
    }
    let len = u32::from_le_bytes(buf[pos..pos + 4].try_into().unwrap()) as usize;
    let crc = u32::from_le_bytes(buf[pos + 4..pos + 8].try_into().unwrap());
    if len > MAX_BODY {
        return Err(corrupt(path, pos, format!("body length {len} exceeds cap")));
    }
    let end = pos + 8 + len;
    if end > buf.len() {
        return Ok(Step::Torn("incomplete body"));
    }
    let body = &buf[pos + 8..end];
    if crc32(body) != crc {
        if end == buf.len() {
            return Ok(Step::Torn("crc mismatch in last record"));
        }
        return Err(corrupt(path, pos, "crc mismatch"));
    }
    let rec = Record::decode(body).map_err(|e| corrupt(path, pos, e.to_string()))?;
    Ok(Step::Record(Box::new(rec), end))
}
