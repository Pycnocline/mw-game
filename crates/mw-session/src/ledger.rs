//! 按玩家与全服限制回执字节。每张表独立编号，淘汰先发布退役下界再释放载荷。
//! 表持有弱引用，重放时把载荷固定到调用结束，账本不会反向锁表。
mod metrics;
use crate::{OpId, PlayerId};
pub use metrics::ReceiptStats;
use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, Mutex},
};

/// 账本上限。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LedgerConfig {
    /// 每玩家回执字节上限。
    pub per_player: usize,
    /// 全服回执字节上限。
    pub total: usize,
    /// 每条回执的固定开销（操作号、摘要、映射节点），估算值。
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

mod payload;
pub use payload::{Payload, Receipt};
use std::sync::atomic::{AtomicU64, Ordering::Release};

/// Priority selects the eviction order. The second field isolates tables of equal priority.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Table(u8, u64);

type Key = (u8, OpId, u64);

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

struct Entry {
    payload: Arc<Payload>,
    retired: Arc<AtomicU64>,
    charge: usize,
}

#[derive(Default)]
struct Account {
    bytes: usize,
    // 服务名次小的先淘汰（场景回执先于命令回执），同名次内最小操作号先淘汰。
    entries: BTreeMap<Key, Entry>,
}

#[derive(Default)]
struct Inner {
    total: usize,
    next_table: u64,
    shared: HashMap<usize, usize>,
    players: HashMap<PlayerId, Account>,
    evictions: u64,
    shared_hits: u64,
    inserts: u64,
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
        let (body, body_len) = shared_part(&payload);
        let charge = payload
            .head()
            .len()
            .checked_add(payload.body().len())
            .and_then(|len| len.checked_add(self.cfg.entry_overhead));
        let mut g = self.lock();
        if op.0 <= retired.load(std::sync::atomic::Ordering::Acquire) {
            return;
        }
        let Some(charge) = charge.filter(|&n| n <= self.cfg.per_player.min(self.cfg.total)) else {
            // An impossible-to-cache result retires only its own prefix.
            retired.fetch_max(op.0, Release);
            let older: Vec<_> = g
                .players
                .get(&player)
                .into_iter()
                .flat_map(|a| a.entries.keys().copied())
                .filter(|&(rank, n, id)| (rank, id) == (table.0, table.1) && n <= op)
                .collect();
            g.evictions += 1 + older.len() as u64;
            for key in older {
                g.release(player, key);
            }
            return;
        };
        if let Some(old) = replace {
            retired.fetch_max(old.0, Release);
            g.release(player, (table.0, old, table.1));
        }
        g.inserts += 1;
        let mut extra = charge;
        if body_len > 0 {
            let refs = g.shared.entry(body).or_default();
            *refs += 1;
            if *refs > 1 {
                g.shared_hits += 1;
                extra -= body_len;
            }
        }
        g.total += extra;
        let account = g.players.entry(player).or_default();
        account.bytes += charge;
        let old = account.entries.insert(
            (table.0, op, table.1),
            Entry {
                payload,
                charge,
                retired: retired.clone(),
            },
        );
        debug_assert!(old.is_none());
        while g
            .players
            .get(&player)
            .is_some_and(|a| a.bytes > self.cfg.per_player)
            && g.evict_oldest(player)
        {}
        while g.total > self.cfg.total {
            let Some(victim) = g
                .players
                .iter()
                .filter(|(_, a)| !a.entries.is_empty())
                .max_by_key(|(p, a)| (a.bytes, std::cmp::Reverse(p.0)))
                .map(|(p, _)| *p)
            else {
                break;
            };
            g.evict_oldest(victim);
        }
    }

    /// Acknowledgement, oversized results and table destruction release only owned entries.
    pub(crate) fn remove(&self, table: Table, player: PlayerId, ops: impl Iterator<Item = OpId>) {
        let mut g = self.lock();
        for op in ops {
            g.release(player, (table.0, op, table.1));
        }
    }

    /// 当前全服回执字节数（共享回复体只计一次）。
    pub fn total_bytes(&self) -> usize {
        self.lock().total
    }
    /// 某玩家名下的回执字节数。
    pub fn player_bytes(&self, player: PlayerId) -> usize {
        self.lock().players.get(&player).map_or(0, |a| a.bytes)
    }
    /// 累计淘汰的回执条数。
    pub fn evictions(&self) -> u64 {
        self.lock().evictions
    }
    /// 累计复用已存在共享回复体的次数。
    pub fn shared_hits(&self) -> u64 {
        self.lock().shared_hits
    }
}

impl Inner {
    fn evict_oldest(&mut self, player: PlayerId) -> bool {
        let Some(key) = self
            .players
            .get(&player)
            .and_then(|a| a.entries.keys().next().copied())
        else {
            return false;
        };
        let (_, op, _) = key;
        self.players[&player].entries[&key]
            .retired
            .fetch_max(op.0, Release);
        self.release(player, key);
        self.evictions += 1;
        true
    }

    fn release(&mut self, player: PlayerId, key: Key) -> Option<Entry> {
        let account = self.players.get_mut(&player)?;
        let entry = account.entries.remove(&key)?;
        account.bytes -= entry.charge;
        let (body, body_len) = shared_part(&entry.payload);
        let last_ref = body_len > 0 && {
            let refs = self.shared.get_mut(&body).expect("shared body");
            *refs -= 1;
            *refs == 0
        };
        if last_ref {
            self.shared.remove(&body);
        }
        self.total -= entry.charge
            - if body_len > 0 && !last_ref {
                body_len
            } else {
                0
            };
        if account.entries.is_empty() {
            self.players.remove(&player);
        }
        Some(entry)
    }
}
