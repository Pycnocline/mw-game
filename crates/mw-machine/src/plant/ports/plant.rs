//! Per-plant port registry and `Plant` integration helpers for non-exposing item ports.
use super::super::{read_lock, write_lock, Notice, Plant};
use super::{apply_deltas, PortHandle, Queue};
use crate::machine::Machine;
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

/// Per-plant registry of non-exposing item ports.
///
/// The map lock is never held while locking any `PortState` or `Machine`, and
/// `PortState` is never held while locking any `Machine`, preventing deadlocks.
#[derive(Default)]
pub(in crate::plant) struct Ports {
    active: AtomicBool,
    flushed: AtomicBool,
    /// Machines moved on without telling their ports, so every mirror is suspect.
    stale: bool,
    queue: Arc<Queue>,
    /// By machine id. A burst renews thousands of mirrors at once, so this is a table.
    map: RwLock<Vec<Option<PortHandle>>>,
    /// Ports of machines whose raw handle is also out. The holder may write at
    /// any time without telling anyone, so these mirrors are renewed every time.
    raw: RwLock<BTreeSet<usize>>,
}

impl Ports {
    pub(in crate::plant) fn is_empty(&self) -> bool {
        !self.active.load(Ordering::Acquire)
    }

    /// Another way of advancing ran and kept no list of changed machines.
    pub(in crate::plant) fn mark_stale(&mut self) {
        self.stale = !self.is_empty();
    }

    pub(super) fn mark_flushed(&self) {
        self.flushed.store(true, Ordering::Release);
    }

    pub(in crate::plant) fn is_flushed(&self) -> bool {
        self.flushed.load(Ordering::Acquire)
    }

    pub(super) fn take_flushed(&self) -> bool {
        self.flushed.swap(false, Ordering::AcqRel)
    }

    pub(super) fn get_or_create(&self, id: usize, machine: &Machine) -> PortHandle {
        if let Some(existing) = read_lock(&self.map).get(id).cloned().flatten() {
            return existing;
        }
        let handle = PortHandle::new(id, &self.queue, machine);
        let mut map = write_lock(&self.map);
        if map.len() <= id {
            map.resize(id + 1, None);
        }
        let entry = map[id].get_or_insert(handle).clone();
        self.active.store(true, Ordering::Release);
        entry
    }

    pub(super) fn get(&self, id: usize) -> Option<PortHandle> {
        (!self.is_empty())
            .then(|| read_lock(&self.map).get(id).cloned().flatten())
            .flatten()
    }

    pub(super) fn remove(&self, id: usize) -> Option<PortHandle> {
        if self.is_empty() {
            return None;
        }
        write_lock(&self.raw).remove(&id);
        let mut map = write_lock(&self.map);
        let removed = map.get_mut(id)?.take();
        while map.last().is_some_and(Option::is_none) {
            map.pop();
        }
        self.active.store(!map.is_empty(), Ordering::Release);
        removed
    }
}

impl Plant {
    pub(crate) fn item_port(&self, index: usize) -> Option<(PortHandle, Notice)> {
        let cell = self.machines.get(&index)?;
        self.publish_resident(index);
        self.parallel.publish(index);
        let handle = self.ports.get_or_create(index, &read_lock(cell));
        self.note_raw_port(index);
        Some((handle, self.watches.notice(index)))
    }

    /// Remember a machine that has both a port and a raw handle.
    pub(in crate::plant) fn note_raw_port(&self, id: usize) {
        if self.ports.get(id).is_some() && self.watches.is_exposed(id) {
            write_lock(&self.ports.raw).insert(id);
        }
    }

    pub(in crate::plant) fn flush_port(&self, index: usize) -> bool {
        let Some(handle) = self.ports.get(index) else {
            return false;
        };
        if !handle.has_pending() {
            return false;
        }
        self.publish_resident(index);
        self.parallel.publish(index);
        let (given, taken) = handle.take_deltas();
        if given.is_empty() && taken.is_empty() {
            return false;
        }
        let cell = if self.parallel.cells.len() == self.next_id {
            &self.parallel.cells[index]
        } else {
            &self.machines[&index]
        };
        apply_deltas(&mut write_lock(cell), given, taken);
        self.ports.mark_flushed();
        true
    }

    pub(in crate::plant) fn flush_port_dirty(&self, index: usize) {
        if let Some(handle) = self.ports.get(index) {
            let (given, taken) = handle.take_deltas();
            if !given.is_empty() || !taken.is_empty() {
                apply_deltas(&mut write_lock(&self.machines[&index]), given, taken);
            }
            handle.mark_dirty();
        }
    }

    pub(in crate::plant) fn retire_port(&self, index: usize, machine: &mut Machine) {
        if let Some(handle) = self.ports.remove(index) {
            let (given, taken) = handle.retire();
            apply_deltas(machine, given, taken);
        }
    }

    /// Apply what pipes moved through the ports since the last flush. Only
    /// queued ports are visited.
    pub(in crate::plant) fn flush_ports(&mut self) -> bool {
        let mut changed = self.ports.take_flushed();
        if changed {
            self.close_resident();
            self.parallel.invalidate();
        }
        if self.ports.is_empty() {
            return changed;
        }
        let mut queued = self.ports.queue.drain();
        queued.sort_unstable();
        queued.dedup();
        for id in queued {
            let Some(handle) = self.ports.get(id) else {
                continue;
            };
            if handle.has_pending() {
                if !changed {
                    self.close_resident();
                    self.parallel.invalidate();
                    changed = true;
                }
                let (given, taken) = handle.take_deltas();
                if let Some(cell) = self.machines.get(&id) {
                    apply_deltas(&mut write_lock(cell), given, taken);
                }
            }
            if handle.has_dirty() {
                self.refresh_port(id);
            }
        }
        self.refresh_raw_ports();
        changed
    }

    /// Renew the mirrors of machines whose raw handle is out.
    pub(in crate::plant) fn refresh_raw_ports(&self) {
        let raw: Vec<usize> = read_lock(&self.ports.raw).iter().copied().collect();
        for id in raw {
            self.refresh_port(id);
        }
    }

    /// Renew the mirror of one machine after it started or finished a batch.
    pub(in crate::plant) fn refresh_port(&self, id: usize) {
        if let (Some(handle), Some(cell)) = (self.ports.get(id), self.machines.get(&id)) {
            self.publish_resident(id);
            self.parallel.publish(id);
            handle.refresh(&read_lock(cell));
        }
    }

    /// [`Self::refresh_port`] for machines in ascending id order, given with their
    /// cells. Only while no window holds machine state outside the cells.
    pub(in crate::plant) fn refresh_cells<'a>(
        &mut self,
        moved: impl Iterator<Item = (usize, &'a Arc<RwLock<Machine>>)>,
    ) {
        let map = self.ports.map.get_mut().unwrap_or_else(|e| e.into_inner());
        for (id, cell) in moved {
            if let Some(Some(handle)) = map.get(id) {
                handle.refresh(&read_lock(cell));
            }
        }
    }

    /// Renew every mirror. For ways of advancing that visit every machine anyway.
    pub(in crate::plant) fn refresh_ports(&mut self) {
        self.ports.stale = false;
        if self.ports.is_empty() {
            return;
        }
        let end = read_lock(&self.ports.map).len();
        for id in 0..end {
            self.refresh_port(id);
        }
    }

    /// Renew every mirror if [`Ports::mark_stale`] was called since the last time.
    pub(in crate::plant) fn refresh_stale_ports(&mut self) {
        if self.ports.stale {
            self.refresh_ports();
        }
    }

    /// Synchronize non-exposing item ports with their owning machines.
    ///
    /// Flushes any pending pipe transfers into machines and refreshes port
    /// mirrors after direct [`Self::machine_mut`] edits.
    pub fn sync_ports(&mut self) {
        self.flush_ports();
        self.refresh_ports();
    }
}
