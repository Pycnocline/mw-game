//! Machine faces for logistics. A face is a handle that lets an item line feed a
//! machine's inputs and drain its outputs while the plant owns the machine.
//!
//! This is the one place that sees both crates: logistics knows only the
//! [`ItemStore`] trait, machines know only [`ItemIo`].

use crate::machine::Machine;
use crate::recipe::ItemId;
use crate::view::ItemIo;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use std::sync::{RwLock, Weak};

/// Seen from a line: `give` fills the machine's inputs, `take` empties its
/// outputs in the priority order of `outputs`. When the machine is gone the face
/// accepts and returns nothing, so no cargo is ever lost to a removed block.
pub struct MachineFace {
    machine: Weak<RwLock<Machine>>,
    outputs: Vec<ItemId>,
}

impl MachineFace {
    pub(crate) fn new(machine: Weak<RwLock<Machine>>, outputs: Vec<ItemId>) -> Self {
        Self { machine, outputs }
    }
}

impl ItemStore for MachineFace {
    fn give(&mut self, stack: Stack) -> u32 {
        self.machine.upgrade().map_or(0, |m| {
            m.write()
                .unwrap_or_else(|e| e.into_inner())
                .insert(stack.item, stack.count)
        })
    }

    fn take(&mut self, max: u32, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        let machine = self.machine.upgrade()?;
        let mut machine = machine.write().unwrap_or_else(|e| e.into_inner());
        for &item in self.outputs.iter().filter(|&&i| filter(i)) {
            let count = machine.extract(item, max);
            if count > 0 {
                return Some(Stack { item, count });
            }
        }
        None
    }

    fn peek(&self, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        let machine = self.machine.upgrade()?;
        let machine = machine.read().unwrap_or_else(|e| e.into_inner());
        self.outputs
            .iter()
            .filter(|&&i| filter(i))
            .map(|&item| Stack {
                item,
                count: machine.output.count(item),
            })
            .find(|s| s.count > 0)
    }
}
