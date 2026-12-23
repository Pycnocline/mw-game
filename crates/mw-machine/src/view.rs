use crate::machine::{Block, Machine};
use crate::recipe::ItemId;
use mw_power::{Energy, Wait};

/// What a machine is doing, in the words the GUI needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Running,
    /// Batches exist but the grid gave them nothing.
    Paused(Wait),
    Idle(Block),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatchView {
    pub seq: u64,
    pub recipe_id: u32,
    pub progress_ms: u64,
    pub duration_ms: u64,
    pub power: u64,
}

/// Read-only machine state for the GUI and scene layers.
pub trait MachineView {
    fn tier(&self) -> u8;
    fn slots(&self) -> usize;
    fn status(&self) -> Status;
    fn batches(&self) -> Vec<BatchView>;
    /// Total energy burned so far, in milliunits.
    fn energy_used(&self) -> Energy;
}

/// Item hand-off used by logistics: put into the inputs, take from the outputs.
pub trait ItemIo {
    fn insert(&mut self, item: ItemId, n: u32) -> u32;
    fn extract(&mut self, item: ItemId, n: u32) -> u32;
}

impl MachineView for Machine {
    fn tier(&self) -> u8 {
        self.tier
    }

    fn slots(&self) -> usize {
        self.slots
    }

    fn status(&self) -> Status {
        if self.is_blocked() {
            return Status::Idle(Block::Switched);
        }
        if self.batches.is_empty() {
            return match self.startable() {
                Err(block) => Status::Idle(block),
                Ok(_) => Status::Paused(self.last_wait),
            };
        }
        if self.last_wait == Wait::None {
            Status::Running
        } else {
            Status::Paused(self.last_wait)
        }
    }

    fn batches(&self) -> Vec<BatchView> {
        self.batches
            .iter()
            .map(|b| BatchView {
                seq: b.seq,
                recipe_id: b.recipe_id,
                progress_ms: b.progress_ms,
                duration_ms: b.mode.duration_ms,
                power: b.mode.power,
            })
            .collect()
    }

    fn energy_used(&self) -> Energy {
        self.energy_used
    }
}

impl ItemIo for Machine {
    fn insert(&mut self, item: ItemId, n: u32) -> u32 {
        self.input.insert(item, n)
    }

    fn extract(&mut self, item: ItemId, n: u32) -> u32 {
        self.output.extract(item, n)
    }
}
