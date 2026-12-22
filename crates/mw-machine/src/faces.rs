//! Machine faces for logistics. A face is a handle that lets an item line feed a
//! machine's inputs and drain its outputs while the plant owns the machine.
//!
//! This is the one place that sees both crates: logistics knows only the
//! [`ItemStore`] trait, machines know only [`ItemIo`].

use crate::machine::Machine;
use crate::recipe::ItemId;
use crate::view::ItemIo;
use mw_logistics::client::Shared;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use std::sync::{Arc, RwLock, Weak};

/// Seen from a line: `give` fills the machine's inputs, `take` empties its
/// outputs in the priority order of `outputs`. When the machine is gone the face
/// accepts and returns nothing, so no cargo is ever lost to a removed block.
pub struct MachineFace {
    machine: Weak<RwLock<Machine>>,
    notice: crate::plant::Notice,
    outputs: Vec<ItemId>,
    catalog_end: ItemId,
    /// 接上来的是哪个面；不按面接入（面件、远程件）为 `None`。
    side: Option<usize>,
}

impl MachineFace {
    pub(crate) fn new(
        (machine, notice): (Weak<RwLock<Machine>>, crate::plant::Notice),
        outputs: Vec<ItemId>,
    ) -> Self {
        Self {
            machine,
            notice,
            outputs,
            catalog_end: 0,
            side: None,
        }
    }

    /// 这个面此刻放不放这一向。调用方传入已经锁住的机器：取放是热路径，
    /// 单为查设置再锁一次会让整厂明显变慢。
    fn open(&self, machine: &Machine, out: bool) -> bool {
        let Some(side) = self.side else { return true };
        let mode = machine.face_mode(side);
        if out {
            mode.gives()
        } else {
            mode.accepts()
        }
    }

    fn priority(&self) -> impl Iterator<Item = ItemId> + '_ {
        (0..self.catalog_end).chain(self.outputs.iter().copied())
    }
}

impl crate::Factory {
    /// Like [`Self::machine_face`] with outputs `(0..end).collect()`, sharing
    /// the same priority and save behavior without allocating a catalog per line.
    pub fn machine_face_range(&self, id: usize, end: ItemId) -> Option<Shared<dyn ItemStore>> {
        self.sided_face(id, end, None)
    }

    /// 同 [`Self::machine_face_range`]，但按 `side` 面的进出设置放行。
    pub fn sided_face(
        &self,
        id: usize,
        end: ItemId,
        side: Option<usize>,
    ) -> Option<Shared<dyn ItemStore>> {
        let (machine, notice) = self.plant.face_handle(id)?;
        let face = MachineFace {
            machine,
            notice,
            outputs: Vec::new(),
            catalog_end: end,
            side,
        };
        Some(Arc::new(RwLock::new(face)))
    }
}

impl ItemStore for MachineFace {
    fn give(&mut self, stack: Stack) -> u32 {
        let Some(machine) = self.machine.upgrade() else {
            return 0;
        };
        let mut machine = machine.write().unwrap_or_else(|e| e.into_inner());
        if !self.open(&machine, false) {
            return 0;
        }
        let n = machine.insert(stack.item, stack.count);
        drop(machine);
        if n > 0 {
            self.notice.changed();
        }
        n
    }

    fn take(&mut self, max: u32, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        let machine = self.machine.upgrade()?;
        let mut machine = machine.write().unwrap_or_else(|e| e.into_inner());
        if !self.open(&machine, true) {
            return None;
        }
        for item in self.priority().filter(|&i| filter(i)) {
            let count = machine.extract(item, max);
            if count > 0 {
                self.notice.changed();
                return Some(Stack { item, count });
            }
        }
        None
    }

    fn take_any(&mut self, max: u32) -> Option<Stack> {
        if self.catalog_end == 0 {
            return self.take(max, &|_| true);
        }
        let machine = self.machine.upgrade()?;
        let mut machine = machine.write().unwrap_or_else(|e| e.into_inner());
        if !self.open(&machine, true) {
            return None;
        }
        let (item, count) = machine.output.take_first(self.catalog_end, max)?;
        self.notice.changed();
        Some(Stack { item, count })
    }

    fn held(&self, item: ItemId) -> Option<u32> {
        let machine = self.machine.upgrade()?;
        let machine = machine.read().unwrap_or_else(|e| e.into_inner());
        Some(machine.input.count(item))
    }

    fn takeable(&self, item: ItemId) -> Option<u32> {
        let machine = self.machine.upgrade()?;
        let machine = machine.read().unwrap_or_else(|e| e.into_inner());
        let open = self.open(&machine, true);
        Some(if open { machine.output.count(item) } else { 0 })
    }

    fn peek(&self, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        let machine = self.machine.upgrade()?;
        let machine = machine.read().unwrap_or_else(|e| e.into_inner());
        if !self.open(&machine, true) {
            return None;
        }
        self.priority()
            .filter(|&i| filter(i))
            .map(|item| Stack {
                item,
                count: machine.output.count(item),
            })
            .find(|s| s.count > 0)
    }
}
