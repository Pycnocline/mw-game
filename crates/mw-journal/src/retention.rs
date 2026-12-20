//! Segment inventory and the (manual, tests-only in the first version) retention API.

use crate::error::JournalError;
use crate::journal::{sync_dir, Journal};
use std::fs;
use std::path::PathBuf;

/// One segment file as known to the open journal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SegmentInfo {
    /// Sequence number of the first record the segment holds (also in its file name).
    pub first_seq: u64,
    /// Highest sequence number stored, `None` while the segment is empty.
    pub last_seq: Option<u64>,
    /// File path.
    pub path: PathBuf,
    /// Valid bytes, header included.
    pub bytes: u64,
}

impl Journal {
    /// Sealed segments that only hold records with `seq <= min_applied_upto`, oldest
    /// first. The active segment is never listed. Pass the minimum `applied_upto`
    /// over all recoverable world generations; backup protection is the caller's job.
    pub fn prunable(&self, min_applied_upto: u64) -> Vec<SegmentInfo> {
        let sealed = self.segments.len().saturating_sub(1);
        self.segments[..sealed]
            .iter()
            .take_while(|s| s.last_seq.is_some_and(|l| l <= min_applied_upto))
            .cloned()
            .collect()
    }

    /// Delete segments. They must be the oldest sealed segments, contiguous from the
    /// start, so no sequence gap appears. Nothing calls this automatically.
    pub fn prune(&mut self, victims: &[SegmentInfo]) -> Result<(), JournalError> {
        let sealed = self.segments.len().saturating_sub(1);
        for (i, v) in victims.iter().enumerate() {
            if i >= sealed || self.segments[i] != *v {
                return Err(JournalError::NotPrunable(v.first_seq));
            }
        }
        for v in victims {
            fs::remove_file(&v.path)?;
        }
        self.segments.drain(..victims.len());
        sync_dir(&self.jdir);
        Ok(())
    }
}
