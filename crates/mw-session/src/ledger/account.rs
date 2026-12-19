//! One ordered ring per table. A player normally has one scene ring and one
//! command ring, so posting a scene never shifts the larger command history.
use super::{Budget, Payload, Table};
use crate::window::Window;
use crate::OpId;
use std::sync::atomic::{AtomicU64, Ordering::Release};
use std::sync::Arc;

#[derive(Default)]
pub(super) struct Account {
    // The provisional charge can briefly exceed a configured usize::MAX limit.
    pub bytes: u128,
    queues: Vec<Queue>,
}

struct Queue {
    table: Table,
    retired: Arc<AtomicU64>,
    entries: Window<Entry>,
}

pub(super) struct Entry {
    pub payload: Arc<Payload>,
    pub charge: usize,
}

impl Account {
    pub fn empty(&self) -> bool {
        self.queues.is_empty()
    }

    pub fn insert(
        &mut self,
        budget: &mut Budget,
        table: Table,
        op: OpId,
        entry: Entry,
        retired: &Arc<AtomicU64>,
        replace: Option<OpId>,
    ) -> Option<Entry> {
        let queue = match self.queues.iter().position(|q| q.table == table) {
            Some(i) => &mut self.queues[i],
            None => {
                if self.queues.is_empty() {
                    self.queues.reserve_exact(2);
                }
                self.queues.push(Queue {
                    table,
                    retired: retired.clone(),
                    entries: Window::default(),
                });
                self.queues.last_mut().unwrap()
            }
        };
        let old = replace.and_then(|id| {
            retired.fetch_max(id.0, Release);
            let old = queue.entries.pop_through(id)?;
            budget.release(&old);
            self.bytes -= old.charge as u128;
            Some(old)
        });
        budget.add(&entry);
        self.bytes += entry.charge as u128;
        queue.entries.insert(op, entry);
        old
    }

    // Prefix removals cover ack, table destruction and oversized results.
    pub fn remove(
        &mut self,
        budget: &mut Budget,
        table: Table,
        through: OpId,
    ) -> (u64, Window<Entry>) {
        let Some(i) = self.queues.iter().position(|q| q.table == table) else {
            return (0, Window::default());
        };
        // Detach a whole ring without copying its entries. Release its frames outside the lock.
        if self.queues[i]
            .entries
            .last()
            .is_some_and(|op| op <= through)
        {
            let entries = self.queues.swap_remove(i).entries;
            for (_, old) in entries.iter() {
                budget.release(old);
                self.bytes -= old.charge as u128;
            }
            return (entries.len() as u64, entries);
        }
        let q = &mut self.queues[i];
        let mut count = 0;
        while let Some(old) = q.entries.pop_through(through) {
            budget.release(&old);
            self.bytes -= old.charge as u128;
            count += 1;
        }
        (count, Window::default())
    }

    pub fn evict(&mut self, budget: &mut Budget) -> Entry {
        // Table registration order only breaks ties after priority and op.
        let (i, _) = self
            .queues
            .iter()
            .enumerate()
            .min_by_key(|(_, q)| (q.table.0, q.entries.first().unwrap(), q.table.1))
            .expect("charged account has a receipt");
        let q = &mut self.queues[i];
        let op = q.entries.first().unwrap();
        q.retired.fetch_max(op.0, Release);
        let old = q.entries.pop_through(op).unwrap();
        self.bytes -= old.charge as u128;
        budget.release(&old);
        budget.evictions += 1;
        if q.entries.first().is_none() {
            self.queues.swap_remove(i);
        }
        old
    }
}
