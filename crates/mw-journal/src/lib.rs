//! Append-only handoff journal (redo log) for one authority instance.
//!
//! The crate is storage-agnostic about payloads: a [`Record`] carries header
//! fields plus opaque per-domain stage bytes and receipt output bytes. It
//! depends on `std` only. Durability needs nothing beyond `File::sync_all`, so
//! it does not use `mw-save`; the world-generation side of recovery
//! (`authority-journal` domain, `applied_upto`) belongs to the host wiring.
//!
//! Layout: `<dir>/journal/j-<first_seq:016x>.mwj`, each segment starting with
//! the header `"MWJ1"`, `u32 version = 1`, `u64 instance`, followed by frames
//! `u32 body_len, u32 crc32(body), body` (all little endian, body at most
//! [`MAX_BODY`] bytes).
//!
//! Recovery rules on [`Journal::open`]: only a truncated (or torn, crc-bad
//! and ending exactly at end of file) record at the very end of the newest
//! segment is tolerated; it is cut off and reported in [`Recovery`]. Any other
//! damage is a [`JournalError::Corrupt`] with segment and offset, and the files
//! are left untouched.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod crc;
mod error;
mod frame;
mod journal;
mod reader;
mod record;
mod retention;

pub use crc::crc32;
pub use error::JournalError;
pub use journal::{Config, Journal, Recovery, DEFAULT_SEGMENT_CAP};
pub use reader::Scan;
pub use record::{DomainStage, Handoff, Kind, Record, MAX_BODY};
pub use retention::SegmentInfo;

/// Segment file magic.
pub const MAGIC: &[u8; 4] = b"MWJ1";
/// Segment format version.
pub const VERSION: u32 = 1;
/// Bytes of the segment header (magic, version, instance).
pub const HEADER_LEN: usize = 16;
