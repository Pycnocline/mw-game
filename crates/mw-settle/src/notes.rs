use crate::{codec, DecodeError};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

const SIDE: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoteKind {
    PowerLost,
    PowerBack,
    StoreFull,
    StoreEmpty,
    Starved,
    OrderDone,
    OrderLate,
    Dormant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    pub at_ms: u64,
    pub base: u32,
    pub kind: NoteKind,
    pub subject: u32,
    pub amount: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MergedNote {
    pub first_ms: u64,
    pub last_ms: u64,
    pub count: u32,
    pub base: u32,
    pub kind: NoteKind,
    pub subject: u32,
    pub amount: u64,
}

impl MergedNote {
    fn key(&self) -> (u32, NoteKind, u32) {
        (self.base, self.kind, self.subject)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Report {
    pub notes: Vec<MergedNote>,
    /// Number of omitted merged groups.
    pub dropped: u32,
}

impl Report {
    pub fn encode(&self) -> Vec<u8> {
        codec::encode(b'R', self)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let report: Self = codec::decode(b'R', bytes)?;
        let n = report.notes.len();
        if n > SIDE * 2 || (report.dropped > 0 && n != SIDE * 2) {
            return Err(DecodeError::Invalid);
        }
        for (i, entry) in report.notes.iter().enumerate() {
            if entry.count == 0
                || entry.first_ms > entry.last_ms
                || (entry.count == 1 && entry.first_ms != entry.last_ms)
            {
                return Err(DecodeError::Invalid);
            }
            // Equal keys may straddle the hidden middle, never a true adjacency.
            if i > 0
                && !(i == SIDE && report.dropped > 0)
                && report.notes[i - 1].key() == entry.key()
            {
                return Err(DecodeError::Invalid);
            }
        }
        Ok(report)
    }
}

/// Online compaction. Retain the prefix forever and roll only the suffix.
/// Continue using the same log across budget interruptions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NoteLog {
    head: Vec<MergedNote>,
    tail: VecDeque<MergedNote>,
    dropped: u32,
}

impl NoteLog {
    pub fn new() -> Self {
        Self::default()
    }

    /// Coalesce consecutive equal identities. Amounts and counts saturate
    /// at their field widths, and never affect the simulated inventory.
    pub fn push(&mut self, n: Note) {
        if let Some(prev) = self.tail.back_mut().or_else(|| self.head.last_mut()) {
            if prev.key() == (n.base, n.kind, n.subject) {
                prev.first_ms = prev.first_ms.min(n.at_ms);
                prev.last_ms = prev.last_ms.max(n.at_ms);
                prev.amount = prev.amount.saturating_add(n.amount);
                prev.count = prev.count.saturating_add(1);
                return;
            }
        }
        let entry = MergedNote {
            first_ms: n.at_ms,
            last_ms: n.at_ms,
            count: 1,
            base: n.base,
            kind: n.kind,
            subject: n.subject,
            amount: n.amount,
        };
        if self.head.len() < SIDE {
            self.head.push(entry);
        } else {
            if self.tail.len() == SIDE {
                self.tail.pop_front();
                self.dropped = self.dropped.saturating_add(1);
            }
            self.tail.push_back(entry);
        }
    }

    pub fn report(&self) -> Report {
        Report {
            notes: self.head.iter().chain(&self.tail).copied().collect(),
            dropped: self.dropped,
        }
    }

    /// The report is a complete checkpoint of the bounded accumulator.
    pub fn encode(&self) -> Vec<u8> {
        self.report().encode()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let Report { mut notes, dropped } = Report::decode(bytes)?;
        let tail = notes.split_off(notes.len().min(SIDE)).into();
        Ok(Self {
            head: notes,
            tail,
            dropped,
        })
    }
}

impl Extend<Note> for NoteLog {
    fn extend<T: IntoIterator<Item = Note>>(&mut self, iter: T) {
        for note in iter {
            self.push(note);
        }
    }
}
