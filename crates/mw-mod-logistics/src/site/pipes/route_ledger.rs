//! 调度账本：近十分钟每个节点收发了多少、没送成的原因按次数排序。
//!
//! 账本只记运行时发生的事，不进存档；规则在 `mw-pathfind` 的 `Ledger`。

use super::route::RouteSet;
use super::*;
use mw_pathfind::logistics_routed_pipes_later::{Event, Failure, Ledger, NodeStats};

/// 账本和节点编号（账本按编号记，编号按首次出现排）。
#[derive(Default)]
pub(super) struct Book {
    ledger: Ledger,
    ids: BTreeMap<BlockPos, u32>,
}

impl Book {
    fn id(&mut self, pos: BlockPos) -> u32 {
        let next = self.ids.len() as u32;
        *self.ids.entry(pos).or_insert(next)
    }
}

impl RouteSet {
    pub(super) fn note_sent(&mut self, at_ms: u64, node: BlockPos, n: u32) {
        let id = self.book.id(node);
        self.book.ledger.record(at_ms, id, Event::Sent(n));
    }

    pub(super) fn note_received(&mut self, at_ms: u64, node: BlockPos, n: u32) {
        let id = self.book.id(node);
        self.book.ledger.record(at_ms, id, Event::Received(n));
    }

    pub(super) fn note_failed(&mut self, at_ms: u64, node: BlockPos, why: Failure) {
        let id = self.book.id(node);
        self.book.ledger.record(at_ms, id, Event::Failed(why));
    }

    /// 每个规划周期末：刷新各节点在途量并丢掉过期记录。
    pub(super) fn settle_book(&mut self, at_ms: u64) {
        self.book.ledger.prune(at_ms);
        let rows: Vec<(BlockPos, u32, u32)> = self
            .runs
            .iter()
            .map(|r| {
                let held: u32 = r.flights.iter().map(|f| f.stack.count).sum();
                let ordered = self
                    .cfgs
                    .get(&r.pos)
                    .map_or(0, |c| c.orders.iter().map(|o| o.1).sum());
                (r.pos, held, ordered)
            })
            .collect();
        for (pos, held, ordered) in rows {
            let id = self.book.id(pos);
            self.book.ledger.set_live(id, held, ordered);
        }
        self.last_ms = at_ms;
    }

    pub(super) fn stats_of(&self, pos: BlockPos) -> NodeStats {
        self.book
            .ids
            .get(&pos)
            .map_or_else(NodeStats::default, |&id| {
                self.book.ledger.stats(id, self.last_ms)
            })
    }

    pub(super) fn failures(&self) -> Vec<(Failure, u32)> {
        self.book.ledger.failure_table(self.last_ms)
    }
}
