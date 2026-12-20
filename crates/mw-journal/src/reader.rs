//! Ordered, crc-checked reading of the journal.

use crate::error::JournalError;
use crate::frame::{self, corrupt, Step};
use crate::journal::Journal;
use crate::record::Record;
use crate::retention::SegmentInfo;
use crate::HEADER_LEN;
use std::collections::VecDeque;
use std::fs;
use std::path::PathBuf;

/// Iterator over records with `seq > after_seq`, in order.
///
/// After the first `Err` (position info in [`JournalError::Corrupt`]) it yields nothing more.
#[derive(Debug)]
pub struct Scan {
    segs: VecDeque<SegmentInfo>,
    instance: u64,
    after: u64,
    buf: Vec<u8>,
    path: PathBuf,
    pos: usize,
    seq: u64,
    done: bool,
}

impl Journal {
    /// Read the records after `after_seq` (0 for all) as of now.
    pub fn scan(&self, after_seq: u64) -> Scan {
        let segs = self
            .segments
            .iter()
            .filter(|s| s.last_seq.is_some_and(|l| l > after_seq))
            .cloned()
            .collect();
        Scan {
            segs,
            instance: self.instance,
            after: after_seq,
            buf: Vec::new(),
            path: PathBuf::new(),
            pos: 0,
            seq: 0,
            done: false,
        }
    }
}

impl Scan {
    fn load(&mut self) -> Result<bool, JournalError> {
        let Some(info) = self.segs.pop_front() else {
            return Ok(false);
        };
        let mut buf = fs::read(&info.path)?;
        buf.truncate(info.bytes as usize); // only what open/append validated
        frame::check_header(&buf, &info.path, self.instance)?;
        (self.buf, self.path, self.pos, self.seq) = (buf, info.path, HEADER_LEN, info.first_seq);
        Ok(true)
    }

    fn step(&mut self) -> Result<Option<Record>, JournalError> {
        loop {
            if self.buf.is_empty() && !self.load()? {
                return Ok(None);
            }
            match frame::next(&self.buf, self.pos, &self.path)? {
                Step::Eof => self.buf.clear(),
                Step::Torn(why) => return Err(corrupt(&self.path, self.pos, why)),
                Step::Record(rec, end) => {
                    if rec.seq != self.seq {
                        return Err(corrupt(
                            &self.path,
                            self.pos,
                            format!("seq {} where {} expected", rec.seq, self.seq),
                        ));
                    }
                    (self.pos, self.seq) = (end, self.seq + 1);
                    if rec.seq > self.after {
                        return Ok(Some(*rec));
                    }
                }
            }
        }
    }
}

impl Iterator for Scan {
    type Item = Result<Record, JournalError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        let r = self.step().transpose();
        if !matches!(r, Some(Ok(_))) {
            self.done = true;
        }
        r
    }
}
