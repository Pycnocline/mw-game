//! Error type of the journal.

use std::fmt;
use std::path::PathBuf;

/// Everything that can go wrong while writing, reading or recovering the journal.
#[derive(Debug)]
pub enum JournalError {
    /// Underlying file system error.
    Io(std::io::Error),
    /// Encoded record body exceeds [`crate::MAX_BODY`]; nothing was written.
    BodyTooLarge {
        /// Encoded body length in bytes.
        len: usize,
    },
    /// A record body is structurally invalid (decode failure of a valid frame).
    Decode(String),
    /// Damage that is not a tolerated torn tail. The files are left as found.
    Corrupt {
        /// Segment file in which the damage was found.
        segment: PathBuf,
        /// Byte offset of the damaged frame or header inside the segment.
        offset: u64,
        /// Human readable cause.
        reason: String,
    },
    /// A segment belongs to another instance than the one being opened.
    InstanceMismatch {
        /// Segment file.
        segment: PathBuf,
        /// Instance requested by the caller.
        expected: u64,
        /// Instance recorded in the segment header.
        found: u64,
    },
    /// Pruning was asked for a segment that is not prunable.
    NotPrunable(u64),
}

impl fmt::Display for JournalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "journal io: {e}"),
            Self::BodyTooLarge { len } => write!(f, "record body {len} bytes exceeds the cap"),
            Self::Decode(m) => write!(f, "record decode: {m}"),
            Self::Corrupt {
                segment,
                offset,
                reason,
            } => {
                write!(
                    f,
                    "corrupt journal {} at offset {offset}: {reason}",
                    segment.display()
                )
            }
            Self::InstanceMismatch {
                segment,
                expected,
                found,
            } => write!(
                f,
                "segment {} has instance {found}, expected {expected}",
                segment.display()
            ),
            Self::NotPrunable(first) => {
                write!(f, "segment starting at seq {first} is not prunable")
            }
        }
    }
}

impl std::error::Error for JournalError {}

impl From<std::io::Error> for JournalError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}
