//! Per-plant port registry and `Plant` integration helpers for non-exposing item ports.
use super::super::{read_lock, write_lock, Notice, Plant};
use super::{apply_deltas, PortHandle};
use crate::machine::Machine;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::RwLock;

/// Per-plant registry of non-exposing item ports.
///
/// The map lock is never held while locking any `PortState` or `Machine`, and
/// `PortState` is never held while locking any `Machine`, preventing deadlocks.
#[derive(Default)]
pub(in crate::plant) struct Ports {
    active: AtomicBool,
    flushed: AtomicBool,
    map: RwLock<BTreeMap<usize, PortHandle>>,
}

impl Ports {
    pub(in crate::plant) fn is_empty(&self) -> bool {
        !self.active.load(Ordering::Acquire)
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
        if let Some(existing) = read_lock(&self.map).get(&id).cloned() {
            return existing;
        }
        let handle = PortHandle::new(machine);
        let mut map = write_lock(&self.map);
        let entry = map.entry(id).or_insert(handle).clone();
        self.active.store(!map.is_empty(), Ordering::Release);
        entry
    }

    pub(super) fn get(&self, id: usize) -> Option<PortHandle> {
        (!self.is_empty())
            .then(|| read_lock(&self.map).get(&id).cloned())
            .flatten()
    }

    pub(super) fn snapshot(&self) -> Vec<(usize, PortHandle)> {
        if self.is_empty() {
            return Vec::new();
        }
        read_lock(&self.map)
            .iter()
            .map(|(&id, h)| (id, h.clone()))
            .collect()
    }

    pub(super) fn remove(&self, id: usize) -> Option<PortHandle> {
        if self.is_empty() {
            return None;
        }
        let mut map = write_lock(&self.map);
        let removed = map.remove(&id);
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
        Some((handle, self.watches.notice(index)))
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

    pub(in crate::plant) fn flush_ports(&mut self) -> bool {
        let mut changed = self.ports.take_flushed();
        if changed {
            self.close_resident();
            self.parallel.invalidate();
        }
        let ports = self.ports.snapshot();
        if ports.is_empty() {
            return changed;
        }
        for (id, handle) in ports {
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
            } else if handle.has_dirty() {
                if let Some(cell) = self.machines.get(&id) {
                    self.publish_resident(id);
                    self.parallel.publish(id);
                    handle.refresh(&read_lock(cell));
                }
            }
        }
        changed
    }

    pub(in crate::plant) fn refresh_ports(&self) {
        let ports = self.ports.snapshot();
        if ports.is_empty() {
            return;
        }
        for (id, handle) in ports {
            if let Some(cell) = self.machines.get(&id) {
                self.publish_resident(id);
                self.parallel.publish(id);
                handle.refresh(&read_lock(cell));
            }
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
