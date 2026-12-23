//! Machine faces for logistics. A face is a non-exposing handle that lets an
//! item line feed a machine's inputs and drain its outputs while the plant owns
//! the machine.
//!
//! This is the one place that sees both crates: logistics knows only the
//! [`ItemStore`] trait, machines know only [`ItemIo`].

use crate::plant::{Notice, PortHandle};
use crate::recipe::ItemId;
use mw_logistics::client::Shared;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, RwLock};

/// Seen from a line: `give` fills the machine's inputs, `take` empties its
/// outputs in the priority order of `outputs`. When the machine is gone the face
/// accepts and returns nothing, so no cargo is ever lost to a removed block.
pub struct MachineFace {
    port: PortHandle,
    notice: Notice,
    outputs: Vec<ItemId>,
    catalog_end: ItemId,
    /// 接上来的是哪个面；不按面接入（面件、远程件）为 `None`。
    side: Option<usize>,
}

impl MachineFace {
    pub(crate) fn new((port, notice): (PortHandle, Notice), outputs: Vec<ItemId>) -> Self {
        Self {
            port,
            notice,
            outputs,
            catalog_end: 0,
            side: None,
        }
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
        let (port, notice) = self.plant.item_port(id)?;
        let face = MachineFace {
            port,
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
        self.port.give(self.side, stack, &self.notice)
    }

    fn take(&mut self, max: u32, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        self.port.take(
            self.side,
            max,
            self.catalog_end,
            &self.outputs,
            filter,
            &self.notice,
        )
    }

    fn take_any(&mut self, max: u32) -> Option<Stack> {
        self.port.take_any(
            self.side,
            max,
            self.catalog_end,
            &self.outputs,
            &self.notice,
        )
    }

    fn held(&self, item: ItemId) -> Option<u32> {
        self.port.held(item)
    }

    fn takeable(&self, item: ItemId) -> Option<u32> {
        self.port.takeable(self.side, item)
    }

    fn supply_watch(&self) -> Option<Arc<AtomicU64>> {
        Some(self.port.supply())
    }

    fn peek(&self, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        self.port
            .peek(self.side, self.catalog_end, &self.outputs, filter)
    }
}
