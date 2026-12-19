//! 按玩家与全服限制回执字节。每张表独立编号，淘汰先发布退役下界再释放载荷。
//! 表持有弱引用，重放时把载荷固定到调用结束，账本不会反向锁表。
mod account;
mod metrics;
mod payload;
mod players;
use crate::{OpId, PlayerId};
use account::{Account, Entry};
pub use metrics::ReceiptStats;
pub use payload::{Payload, Receipt};
use players::Players;
use std::sync::atomic::{
    AtomicU64,
    Ordering::{Acquire, Release},
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

/// 账本上限。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LedgerConfig {
    /// 每玩家回执字节上限。
    pub per_player: usize,
    /// 全服回执字节上限。
    pub total: usize,
    /// 每条回执的固定开销（操作号、摘要、窗口与账本条目），估算值。
    pub entry_overhead: usize,
}

impl Default for LedgerConfig {
    fn default() -> Self {
        Self {
            per_player: 16 << 20,
            total: 256 << 20,
            entry_overhead: 48,
        }
    }
}

impl LedgerConfig {
    /// 不限量，供不关心内存上限的独立 `OpTable` 使用。
    pub const fn unbounded() -> Self {
        Self {
            per_player: usize::MAX,
            total: usize::MAX,
            entry_overhead: 0,
        }
    }
}

/// Priority selects the eviction order. The second field isolates tables of equal priority.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Table(u8, u64);

// A live ledger entry pins the allocation, so its address cannot be reused.
// Format 1 stores an opaque result. Restored equal results share the whole payload.
fn shared_part(payload: &Arc<Payload>) -> (usize, usize) {
    if payload.body().is_empty() {
        (Arc::as_ptr(payload) as usize, payload.head().len())
    } else {
        (
            Arc::as_ptr(payload.body()) as *const u8 as usize,
            payload.body().len(),
        )
    }
}

#[derive(Default)]
struct Budget {
    total: u128,
    shared: HashMap<usize, usize>,
    evictions: u64,
    shared_hits: u64,
    inserts: u64,
}

impl Budget {
    fn add(&mut self, entry: &Entry) {
        self.inserts += 1;
        self.total += entry.charge as u128;
        let (body, len) = shared_part(&entry.payload);
        if len > 0 {
            let refs = self.shared.entry(body).or_default();
            *refs += 1;
            if *refs > 1 {
                self.shared_hits += 1;
                self.total -= len as u128;
            }
        }
    }

    fn release(&mut self, entry: &Entry) {
        let (body, len) = shared_part(&entry.payload);
        let mut refund = entry.charge;
        if len > 0 {
            let std::collections::hash_map::Entry::Occupied(mut slot) = self.shared.entry(body)
            else {
                unreachable!("missing shared body");
            };
            if *slot.get() == 1 {
                slot.remove();
            } else {
                *slot.get_mut() -= 1;
                refund -= len;
            }
        }
        self.total -= refund as u128;
    }
}

#[derive(Default)]
struct Inner {
    next_table: u64,
    players: Players,
    budget: Budget,
    locks: u64,
    contended: u64,
    wait_ns: u64,
}

/// 多个 `OpTable` 共用的回执账本。
pub struct ReceiptLedger {
    cfg: LedgerConfig,
    inner: Mutex<Inner>,
    metrics: metrics::Metrics,
}

impl ReceiptLedger {
    /// 按上限创建。
    pub fn new(cfg: LedgerConfig) -> Arc<Self> {
        Arc::new(Self {
            cfg,
            inner: Mutex::default(),
            metrics: metrics::Metrics::default(),
        })
    }

    pub(crate) fn register(&self, rank: u8) -> Table {
        let mut g = self.lock();
        g.next_table += 1;
        Table(rank, g.next_table)
    }

    // Release the previous window entry in the same critical section. A temporary
    // extra charge could otherwise evict an unrelated player's valid receipt.
    pub(crate) fn insert(
        &self,
        table: Table,
        player: PlayerId,
        op: OpId,
        payload: Arc<Payload>,
        retired: &Arc<AtomicU64>,
        replace: Option<OpId>,
    ) {
        let charge = payload
            .head()
            .len()
            .checked_add(payload.body().len())
            .and_then(|n| n.checked_add(self.cfg.entry_overhead));
        let mut g = self.lock();
        if op.0 <= retired.load(Acquire) {
            return;
        }
        let Inner {
            players, budget, ..
        } = &mut *g;
        let Some(charge) = charge.filter(|&n| n <= self.cfg.per_player.min(self.cfg.total)) else {
            retired.fetch_max(op.0, Release);
            budget.evictions += 1;
            let removed = players.existing(player, |a| {
                let (count, entries) = a.remove(budget, table, op);
                budget.evictions += count;
                entries
            });
            drop(g);
            drop(removed);
            return;
        };
        // Keep one detached entry until unlock, without an unbounded cleanup list.
        let mut old = players.edit(player, |account| {
            let mut old = account.insert(
                budget,
                table,
                op,
                Entry { payload, charge },
                retired,
                replace,
            );
            while account.bytes > self.cfg.per_player as u128 {
                old.get_or_insert(account.evict(budget));
            }
            old
        });
        while budget.total > self.cfg.total as u128 {
            old.get_or_insert(players.evict(|account| account.evict(budget)));
        }
        // The outgoing ring entry can own the last reference to a large frame.
        drop(g);
        drop(old);
    }

    pub(crate) fn remove(&self, table: Table, player: PlayerId, through: OpId) {
        let mut g = self.lock();
        let Inner {
            players, budget, ..
        } = &mut *g;
        let removed = players.existing(player, |a| a.remove(budget, table, through));
        drop(g);
        drop(removed);
    }

    /// 当前全服回执字节数（共享回复体只计一次）。
    pub fn total_bytes(&self) -> usize {
        self.lock().budget.total as usize
    }
    /// 某玩家名下的回执字节数。
    pub fn player_bytes(&self, player: PlayerId) -> usize {
        self.lock().players.bytes(player)
    }
    /// 累计淘汰的回执条数。
    pub fn evictions(&self) -> u64 {
        self.lock().budget.evictions
    }
    /// 累计复用已存在共享回复体的次数。
    pub fn shared_hits(&self) -> u64 {
        self.lock().budget.shared_hits
    }
}
