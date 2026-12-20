//! Idempotent admission and bounded, ordered replay windows.
use crate::ledger::{LedgerConfig, Payload, ReceiptLedger, Table};
use crate::window::Window;
use crate::{Digest, OpId, PlayerId, Receipt, SessionError};
use std::collections::BTreeMap;
use std::sync::atomic::{
    AtomicU64,
    Ordering::{Acquire, Release},
};
use std::sync::{Arc, Weak};

#[derive(Debug, PartialEq, Eq)]
pub enum Admit {
    New,
    Replay(Receipt),
    InFlight,
    Conflict,
    Stale { floor: OpId },
    Invalid,
}

#[derive(Default, Debug)]
pub(crate) struct History {
    // Inclusive. Shared only with this player's entries of this operation table.
    pub retired: Arc<AtomicU64>,
    pub done: Window<(Digest, Weak<Payload>)>,
    running: BTreeMap<OpId, Digest>,
}

impl History {
    pub fn prefix(&self) -> u64 {
        self.retired.load(Acquire)
    }
    fn floor(&self) -> OpId {
        OpId(self.prefix().saturating_add(1))
    }
    // Entries removed by the ledger always form a prefix. No per-slot locks or window scan.
    fn settle(&mut self) {
        let prefix = OpId(self.prefix());
        while self.done.pop_through(prefix).is_some() {}
    }
}

/// Save together with the inventory state after commit. An unfinished transaction
/// must have no persistent side effects. Only the retired prefix and receipts persist.
#[derive(Debug)]
pub struct OpTable {
    window: usize,
    pub(crate) players: BTreeMap<PlayerId, History>,
    ledger: Arc<ReceiptLedger>,
    table: Table,
}

impl std::fmt::Debug for ReceiptLedger {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ReceiptLedger")
    }
}

impl Drop for OpTable {
    fn drop(&mut self) {
        for (&p, h) in &self.players {
            if h.done.first().is_some() {
                self.ledger.remove(self.table, p, OpId(u64::MAX));
            }
        }
    }
}

impl Default for OpTable {
    fn default() -> Self {
        Self::new(128)
    }
}

impl OpTable {
    /// 不限字节的独立表，窗口按条数裁剪。
    pub fn new(window: usize) -> Self {
        Self::with_ledger(window, ReceiptLedger::new(LedgerConfig::unbounded()), 0)
    }

    /// 接入共享账本。名次小的服务先被淘汰，名次相同的表仍各有独立的操作号空间。
    pub fn with_ledger(window: usize, ledger: Arc<ReceiptLedger>, rank: u8) -> Self {
        Self {
            window,
            players: BTreeMap::new(),
            table: ledger.register(rank),
            ledger,
        }
    }

    pub fn floor(&self, p: PlayerId) -> OpId {
        self.players.get(&p).map_or(OpId(1), History::floor)
    }

    /// 查询与玩家、原号和摘要完全匹配的存活回执，不接纳新操作。
    pub fn receipt(&self, p: PlayerId, op: OpId, digest: Digest) -> Option<Receipt> {
        let h = self.players.get(&p)?;
        let (saved, slot) = h.done.get(op)?;
        let payload = slot.upgrade()?;
        (*saved == digest && op.0 > h.prefix()).then_some(Receipt(payload))
    }

    /// 返回已见操作号上界，供新客户端从其后开始编号。含已退役和在途操作。
    pub fn high_water(&self, p: PlayerId) -> OpId {
        let Some(h) = self.players.get(&p) else {
            return OpId(0);
        };
        let running = h.running.last_key_value().map(|(&op, _)| op);
        h.done
            .last()
            .max(running)
            .unwrap_or(OpId(0))
            .max(OpId(h.prefix()))
    }

    pub fn admit(&mut self, p: PlayerId, op: OpId, d: Digest) -> Admit {
        let result = self.check(p, op, d);
        self.ledger.record(&result);
        result
    }

    fn check(&mut self, p: PlayerId, op: OpId, d: Digest) -> Admit {
        if op.0 == 0 {
            return Admit::Invalid;
        }
        let h = self.players.entry(p).or_default();
        if op.0 <= h.prefix() {
            return Admit::Stale { floor: h.floor() };
        }
        if let Some((old, slot)) = h.done.get(op) {
            // Pin first, then check the prefix, even when another sender still pins this body.
            return match slot.upgrade() {
                Some(_) if op.0 <= h.prefix() => Admit::Stale { floor: h.floor() },
                Some(payload) if *old == d => Admit::Replay(Receipt(payload)),
                Some(_) => Admit::Conflict,
                None => {
                    h.retired.fetch_max(op.0, Release);
                    Admit::Stale { floor: h.floor() }
                }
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
        self.commit_payload(p, op, Payload::plain(result))
    }

    /// 提交带共享回复体的回执。头部归这个玩家，回复体可以被多个玩家的回执共用。
    pub fn commit_shared(
        &mut self,
        p: PlayerId,
        op: OpId,
        head: Vec<u8>,
        body: Arc<[u8]>,
    ) -> Result<(), SessionError> {
        self.commit_payload(p, op, Payload::shared(head, body))
    }

    fn commit_payload(
        &mut self,
        p: PlayerId,
        op: OpId,
        payload: Payload,
    ) -> Result<(), SessionError> {
        let h = self.players.get_mut(&p).ok_or(SessionError::NotInFlight)?;
        let d = h.running.remove(&op).ok_or(SessionError::NotInFlight)?;
        self.cache(p, op, d, Arc::new(payload));
        Ok(())
    }

    pub(crate) fn cache(&mut self, p: PlayerId, op: OpId, d: Digest, payload: Arc<Payload>) {
        let h = self.players.get_mut(&p).expect("known player");
        h.settle();
        if op.0 <= h.prefix() {
            return;
        }
        let replace = if h.done.len() >= self.window {
            let oldest = h.done.first().unwrap_or(op);
            if op <= oldest {
                h.retired.fetch_max(op.0, Release);
                return;
            }
            Some(oldest)
        } else {
            None
        };
        let slot = Arc::downgrade(&payload);
        self.ledger
            .insert(self.table, p, op, payload, &h.retired, replace);
        // Pop before push so a full steady-state ring never grows by one.
        h.settle();
        if op.0 > h.prefix() {
            h.done.insert(op, (d, slot));
        }
    }

    /// Use only after rolling back all side effects.
    pub fn abort(&mut self, p: PlayerId, op: OpId) {
        if let Some(h) = self.players.get_mut(&p) {
            h.running.remove(&op);
            if h.running.is_empty() && h.done.first().is_none() && h.prefix() == 0 {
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
        if h.retired.fetch_max(up_to.0, Release) < up_to.0 {
            self.ledger.remove(self.table, p, up_to);
        }
        h.settle();
        // Keep the retired prefix, but don't pin a large empty ring per inactive player.
        if h.done.first().is_none() {
            h.done = Window::default();
        }
    }
}
