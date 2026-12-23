//! A host's handle for reading one machine and switching it off, used by covers.

use crate::machine::Machine;
use crate::view::{MachineView, Status};
use std::sync::{RwLock, Weak};

/// Reads and switches one machine while the plant owns it. A removed machine
/// reads as empty and ignores the switch.
pub struct MachineProbe {
    machine: Weak<RwLock<Machine>>,
    notice: crate::plant::Notice,
}

impl crate::Factory {
    /// A probe on machine `id`.
    pub fn machine_probe(&self, id: usize) -> Option<MachineProbe> {
        let (machine, notice) = self.plant.face_handle(id)?;
        Some(MachineProbe { machine, notice })
    }
}

impl MachineProbe {
    fn read<T>(&self, f: impl FnOnce(&Machine) -> T) -> Option<T> {
        let machine = self.machine.upgrade()?;
        let guard = machine.read().unwrap_or_else(|e| e.into_inner());
        Some(f(&guard))
    }

    /// The fullest output slot as (items, slot capacity). A machine that
    /// produces nothing (a relief valve) reads its fullest input tank instead,
    /// as (milliliters, capacity).
    pub fn stock(&self) -> (u32, u32) {
        self.read(|m| {
            if m.output.default_cap() == 0 && m.tanks_out.is_empty() {
                return fullest_tank(&m.tanks_in);
            }
            m.output
                .stock()
                .map(|(item, n)| {
                    let cap = n
                        .saturating_add(m.output.space(item))
                        .saturating_add(m.output.reserved(item));
                    (n, cap)
                })
                .max_by_key(|&(n, cap)| u64::from(n) * 1_000_000 / u64::from(cap.max(1)))
                .unwrap_or((0, 0))
        })
        .unwrap_or((0, 0))
    }

    /// The first running batch as (elapsed, duration) in milliseconds.
    pub fn progress(&self) -> (u32, u32) {
        let clamp = |v: u64| u32::try_from(v).unwrap_or(u32::MAX);
        self.read(|m| {
            m.batches()
                .first()
                .map_or((0, 0), |b| (clamp(b.progress_ms), clamp(b.duration_ms)))
        })
        .unwrap_or((0, 0))
    }

    /// Whether the machine has a batch and power for it.
    pub fn working(&self) -> bool {
        self.read(|m| m.status() == Status::Running)
            .unwrap_or(false)
    }

    /// The pinned recipe, or else the one being worked on.
    pub fn current_recipe(&self) -> Option<u32> {
        self.read(|m| {
            m.recipe_choice()
                .or_else(|| m.batches().first().map(|b| b.recipe_id))
        })
        .flatten()
    }

    /// Switches the machine off or back on. Contents and progress stay.
    pub fn set_paused(&self, paused: bool) {
        let Some(machine) = self.machine.upgrade() else {
            return;
        };
        let mut guard = machine.write().unwrap_or_else(|e| e.into_inner());
        if guard.paused != paused {
            guard.paused = paused;
            drop(guard);
            self.notice.changed();
        }
    }

    /// Drive a controlled valve's open state from a signal (`None` falls back to manual).
    pub fn set_signal_open(&self, open: Option<bool>) {
        let Some(machine) = self.machine.upgrade() else {
            return;
        };
        let mut guard = machine.write().unwrap_or_else(|e| e.into_inner());
        if guard.signal_open != open {
            guard.signal_open = open;
            drop(guard);
            self.notice.changed();
        }
    }

    /// Set a controlled valve's manual open/close toggle.
    pub fn set_manual_open(&self, open: bool) {
        let Some(machine) = self.machine.upgrade() else {
            return;
        };
        let mut guard = machine.write().unwrap_or_else(|e| e.into_inner());
        if guard.valve_open != open {
            guard.valve_open = open;
            drop(guard);
            self.notice.changed();
        }
    }

    /// Whether a controlled valve is effectively open (always `true` if uncontrolled).
    pub fn is_open(&self) -> bool {
        self.read(|m| !m.is_controlled() || m.effective_open())
            .unwrap_or(false)
    }
}

fn fullest_tank(tanks: &[mw_logistics::client::Shared<mw_logistics::store::Tank>]) -> (u32, u32) {
    tanks
        .iter()
        .map(|t| {
            let t = t.read().unwrap_or_else(|e| e.into_inner());
            (t.amount(), t.capacity())
        })
        .max_by_key(|&(n, cap)| u64::from(n) * 1_000_000 / u64::from(cap.max(1)))
        .unwrap_or((0, 0))
}
