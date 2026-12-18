use crate::{Digest, OpId, PlayerId, SessionError};
use std::collections::BTreeMap;

#[derive(Debug, PartialEq, Eq)]
pub enum Admit<'a> {
    New,
    Replay(&'a [u8]),
    InFlight,
    Conflict,
    Stale { floor: OpId },
    Invalid,
}

#[derive(Default, Debug)]
pub(crate) struct History {
    // Inclusive. It remains possible to retire u64::MAX without wrapping to zero.
    pub retired: u64,
    pub done: BTreeMap<OpId, (Digest, Vec<u8>)>,
    running: BTreeMap<OpId, Digest>,
}

impl History {
    fn floor(&self) -> OpId {
        OpId(self.retired.saturating_add(1))
    }
    pub fn trim(&mut self, window: usize) {
        while self.done.len() > window {
            if let Some((op, _)) = self.done.pop_first() {
                self.retired = op.0;
            }
        }
    }
}

/// Save together with the inventory state after commit. An unfinished transaction
/// must have no persistent side effects. Only the retired prefix and receipts persist.
#[derive(Debug)]
pub struct OpTable {
    pub(crate) window: usize,
    pub(crate) players: BTreeMap<PlayerId, History>,
}

impl Default for OpTable {
    fn default() -> Self {
        Self::new(128)
    }
}

impl OpTable {
    pub fn new(window: usize) -> Self {
        Self {
            window,
            players: BTreeMap::new(),
        }
    }

    pub fn floor(&self, p: PlayerId) -> OpId {
        self.players.get(&p).map_or(OpId(1), History::floor)
    }

    pub fn admit(&mut self, p: PlayerId, op: OpId, d: Digest) -> Admit<'_> {
        if op.0 == 0 {
            return Admit::Invalid;
        }
        let h = self.players.entry(p).or_default();
        if op.0 <= h.retired {
            return Admit::Stale { floor: h.floor() };
        }
        if let Some((old, result)) = h.done.get(&op) {
            return if *old == d {
                Admit::Replay(result)
            } else {
                Admit::Conflict
            };
        }
        if let Some(old) = h.running.get(&op) {
            return if *old == d {
                Admit::InFlight
            } else {
                Admit::Conflict
            };
        }
        h.running.insert(op, d);
        Admit::New
    }

    pub fn commit(&mut self, p: PlayerId, op: OpId, result: Vec<u8>) -> Result<(), SessionError> {
        let h = self.players.get_mut(&p).ok_or(SessionError::NotInFlight)?;
        let d = h.running.remove(&op).ok_or(SessionError::NotInFlight)?;
        // Out-of-order completions can retire an earlier operation while it runs.
        if op.0 > h.retired {
            h.done.insert(op, (d, result));
            h.trim(self.window);
        }
        Ok(())
    }

    /// Use only after rolling back all side effects.
    pub fn abort(&mut self, p: PlayerId, op: OpId) {
        if let Some(h) = self.players.get_mut(&p) {
            h.running.remove(&op);
            if h.running.is_empty() && h.done.is_empty() && h.retired == 0 {
                self.players.remove(&p);
            }
        }
    }

    /// The client promises never to request a new operation within this prefix.
    pub fn ack(&mut self, p: PlayerId, up_to: OpId) {
        if up_to.0 == 0 {
            return;
        }
        let h = self.players.entry(p).or_default();
        if h.retired >= up_to.0 {
            return;
        }
        h.retired = up_to.0;
        while h.done.first_key_value().is_some_and(|(id, _)| *id <= up_to) {
            h.done.pop_first();
        }
    }
}
