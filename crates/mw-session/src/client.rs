use crate::{digest, Digest, OpId, SessionError};
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Outbox {
    last: u64,
    pending: BTreeMap<OpId, (Digest, Vec<u8>)>,
    paused: bool,
}
impl Outbox {
    pub fn new() -> Self {
        Self::default()
    }
    /// 新操作的编号必须高于服务端已见上界，保留原在途号和载荷。
    pub fn advance_past(&mut self, seen: OpId) {
        self.last = self.last.max(seen.0);
    }
    pub fn submit(&mut self, payload: Vec<u8>) -> Result<(OpId, Digest), SessionError> {
        if self.paused {
            return Err(SessionError::Paused);
        }
        self.last = self.last.checked_add(1).ok_or(SessionError::Exhausted)?;
        let op = OpId(self.last);
        let d = digest(&payload);
        self.pending.insert(op, (d, payload));
        Ok((op, d))
    }
    pub fn on_result(&mut self, op: OpId) {
        self.pending.remove(&op);
    }
    pub fn pause(&mut self) {
        self.paused = true
    }
    pub fn resume(&mut self) -> Vec<(OpId, Digest, Vec<u8>)> {
        self.paused = false;
        self.pending
            .iter()
            .map(|(&op, (d, b))| (op, *d, b.clone()))
            .collect()
    }
    pub fn ack_upto(&self) -> OpId {
        self.pending
            .first_key_value()
            .map_or(OpId(self.last), |(op, _)| OpId(op.0 - 1))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewAction {
    Apply,
    Duplicate,
    Stale,
    Gap,
}
#[derive(Default, Debug)]
pub struct WorldView {
    pub applied: u64,
}
impl WorldView {
    pub fn on_snapshot(&mut self, version: u64) -> ViewAction {
        if version < self.applied {
            return ViewAction::Stale;
        }
        if version == self.applied {
            return ViewAction::Duplicate;
        }
        self.applied = version;
        ViewAction::Apply
    }
    pub fn on_delta(&mut self, from: u64, to: u64) -> ViewAction {
        if to <= self.applied {
            return ViewAction::Duplicate;
        }
        // A partly overlapping update cannot be applied to a different base.
        if from != self.applied {
            return ViewAction::Gap;
        }
        self.applied = to;
        ViewAction::Apply
    }
}
