//! Dense player accounts and an indexed max heap. Each live player owns one
//! node, even after many updates. Heap movement never moves a receipt queue.
use super::Account;
use crate::PlayerId;
use std::cmp::Reverse;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Players {
    by_id: HashMap<PlayerId, usize>,
    rows: Vec<Row>,
    heap: Vec<usize>,
}

struct Row {
    player: PlayerId,
    pos: usize,
    account: Account,
}

impl Row {
    fn priority(&self) -> (u128, Reverse<PlayerId>) {
        (self.account.bytes, Reverse(self.player))
    }
}

impl Players {
    pub fn bytes(&self, p: PlayerId) -> usize {
        self.by_id
            .get(&p)
            .map_or(0, |&i| self.rows[i].account.bytes as usize)
    }

    pub fn max_bytes(&self) -> usize {
        self.heap
            .first()
            .map_or(0, |&i| self.rows[i].account.bytes as usize)
    }

    /// Mutate one account and repair the ranking once, after all replacements
    /// and per-player evictions. Returning an empty account removes both indices.
    pub fn edit<R>(&mut self, p: PlayerId, change: impl FnOnce(&mut Account) -> R) -> R {
        let i = *self.by_id.entry(p).or_insert_with(|| {
            let i = self.rows.len();
            self.rows.push(Row {
                player: p,
                pos: self.heap.len(),
                account: Account::default(),
            });
            self.heap.push(i);
            i
        });
        self.change(i, change)
    }

    pub fn existing<R>(
        &mut self,
        p: PlayerId,
        change: impl FnOnce(&mut Account) -> R,
    ) -> Option<R> {
        let i = *self.by_id.get(&p)?;
        Some(self.change(i, change))
    }

    pub fn evict<R>(&mut self, change: impl FnOnce(&mut Account) -> R) -> R {
        self.change(self.heap[0], change)
    }

    fn change<R>(&mut self, i: usize, change: impl FnOnce(&mut Account) -> R) -> R {
        let row = &mut self.rows[i];
        let pos = row.pos;
        let old = row.account.bytes;
        let fresh = row.account.empty();
        let result = change(&mut row.account);
        if row.account.empty() {
            self.remove(i, pos);
        } else if fresh || row.account.bytes != old {
            self.repair(pos);
        }
        result
    }

    fn remove(&mut self, i: usize, pos: usize) {
        self.heap.swap_remove(pos);
        if pos < self.heap.len() {
            self.rows[self.heap[pos]].pos = pos;
        }
        let row = self.rows.swap_remove(i);
        self.by_id.remove(&row.player);
        // The final row may itself be the heap node moved into the hole above.
        if let Some(moved) = self.rows.get(i) {
            self.heap[moved.pos] = i;
            *self.by_id.get_mut(&moved.player).unwrap() = i;
        }
        if pos < self.heap.len() {
            self.repair(pos);
        }
    }

    fn greater(&self, a: usize, b: usize) -> bool {
        self.rows[self.heap[a]].priority() > self.rows[self.heap[b]].priority()
    }

    fn exchange(&mut self, a: usize, b: usize) {
        self.heap.swap(a, b);
        self.rows[self.heap[a]].pos = a;
        self.rows[self.heap[b]].pos = b;
    }

    fn repair(&mut self, mut pos: usize) {
        let start = pos;
        while pos > 0 && self.greater(pos, (pos - 1) / 2) {
            self.exchange(pos, (pos - 1) / 2);
            pos = (pos - 1) / 2;
        }
        if pos != start {
            return;
        }
        while 2 * pos + 1 < self.heap.len() {
            let mut child = 2 * pos + 1;
            if child + 1 < self.heap.len() && self.greater(child + 1, child) {
                child += 1;
            }
            if !self.greater(child, pos) {
                break;
            }
            self.exchange(pos, child);
            pos = child;
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Admit, Digest, LedgerConfig, OpId, OpTable, PlayerId, ReceiptLedger};

    #[test]
    fn ranking_and_reverse_indices_remain_one_to_one_under_churn() {
        let ledger = ReceiptLedger::new(LedgerConfig {
            total: 4096,
            ..LedgerConfig::default()
        });
        let mut table = OpTable::with_ledger(16, ledger.clone(), 0);
        for n in 1..=6000u64 {
            let p = PlayerId((n % 37) * 1_000_000_007);
            assert_eq!(table.admit(p, OpId(n), Digest(n)), Admit::New);
            table.commit(p, OpId(n), vec![0; n as usize % 93]).unwrap();
            if n % 5 == 0 {
                table.ack(p, OpId(n));
            }
            let guard = ledger.lock();
            let index = &guard.players;
            assert_eq!(index.rows.len(), index.heap.len());
            assert_eq!(index.by_id.len(), index.heap.len());
            for (pos, &i) in index.heap.iter().enumerate() {
                let row = &index.rows[i];
                assert_eq!(row.pos, pos);
                assert_eq!(index.by_id[&row.player], i);
                assert!(!row.account.empty());
                assert!(pos == 0 || !index.greater(pos, (pos - 1) / 2));
            }
        }
        drop(table);
        assert!(ledger.lock().players.heap.is_empty());
    }
}
