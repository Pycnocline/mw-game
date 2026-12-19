//! Operation numbers can be sparse and finish out of order. Keep only live
//! numbers in a ring, ordered for prefix retirement and format-1 snapshots.
use crate::OpId;
use std::collections::VecDeque;

#[derive(Debug)]
pub(crate) struct Window<T>(VecDeque<(OpId, T)>);

impl<T> Default for Window<T> {
    fn default() -> Self {
        Self(VecDeque::new())
    }
}

impl<T> Window<T> {
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn first(&self) -> Option<OpId> {
        self.0.front().map(|e| e.0)
    }

    pub fn last(&self) -> Option<OpId> {
        self.0.back().map(|e| e.0)
    }

    pub fn get(&self, op: OpId) -> Option<&T> {
        let last = self.0.back()?;
        if op > last.0 {
            return None;
        }
        if op == last.0 {
            return Some(&last.1);
        }
        let i = self.0.binary_search_by_key(&op, |e| e.0).ok()?;
        Some(&self.0[i].1)
    }

    pub fn insert(&mut self, op: OpId, value: T) {
        if self.0.back().is_none_or(|e| e.0 < op) {
            self.0.push_back((op, value));
        } else {
            let i = self
                .0
                .binary_search_by_key(&op, |e| e.0)
                .expect_err("operation already committed");
            self.0.insert(i, (op, value));
        }
    }

    pub fn pop_through(&mut self, limit: OpId) -> Option<T> {
        if self.first()? > limit {
            return None;
        }
        self.0.pop_front().map(|e| e.1)
    }

    pub fn iter(&self) -> impl Iterator<Item = &(OpId, T)> {
        self.0.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_ack_reclaims_storage_but_keeps_the_floor() {
        use crate::{Admit, Digest, OpTable, PlayerId};
        let mut table = OpTable::default();
        let p = PlayerId(1);
        for n in 1..=128 {
            assert_eq!(table.admit(p, OpId(n), Digest(n)), Admit::New);
            table.commit(p, OpId(n), vec![]).unwrap();
        }
        table.ack(p, OpId(127));
        assert_eq!(table.players[&p].done.len(), 1);
        table.ack(p, OpId(128));
        assert_eq!(table.players[&p].done.0.capacity(), 0);
        assert_eq!(table.floor(p), OpId(129));
        assert_eq!(
            table.admit(p, OpId(128), Digest(128)),
            Admit::Stale { floor: OpId(129) }
        );
    }

    #[test]
    fn sparse_keys_and_late_inserts_after_wrap_do_not_grow_the_buffer() {
        let mut ring = Window::default();
        for n in 1..=16 {
            ring.insert(OpId(4 * n), n);
        }
        let size = ring.0.capacity();
        for n in 17..10_001 {
            assert_eq!(ring.pop_through(OpId(4 * (n - 16))), Some(n - 16));
            ring.insert(OpId(4 * n), n);
        }
        for n in 9985..=9987 {
            assert_eq!(ring.pop_through(OpId(4 * n)), Some(n));
        }
        ring.insert(OpId(u64::MAX), 42);
        ring.insert(OpId(39999), 3);
        ring.insert(OpId(39955), 2);
        assert_eq!(ring.0.capacity(), size);
        assert_eq!(ring.len(), 16);
        assert!(ring.iter().map(|e| e.0).is_sorted());
        assert_eq!(ring.get(OpId(39955)), Some(&2));
        assert_eq!(ring.get(OpId(39999)), Some(&3));
        assert_eq!(ring.get(OpId(39996)), Some(&9999));
        assert_eq!(ring.get(OpId(40000)), Some(&10000));
        assert_eq!(ring.get(OpId(u64::MAX - 1)), None);
        assert_eq!(ring.get(OpId(u64::MAX)), Some(&42));
    }
}
