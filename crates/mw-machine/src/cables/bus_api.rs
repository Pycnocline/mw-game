//! Registration and pairing for busbar blocks on a [`CableMap`].

use super::{BusBlock, CableMap};
use mw_world::{BlockId, BlockPos};

impl CableMap {
    /// Register a busbar line or relay, a bus terminal or a remote station.
    pub fn register_bus(&mut self, block: BlockId, kind: BusBlock) {
        self.layout = None;
        self.bus.register(block, kind);
    }

    pub fn is_bus(&self, block: BlockId) -> bool {
        self.bus.is_bus(block)
    }

    /// Pair two remote stations. A station has one partner at a time.
    pub fn pair_remote(&mut self, a: BlockPos, b: BlockPos) -> Result<(), &'static str> {
        self.bus.pair(a, b)?;
        self.layout = None;
        Ok(())
    }

    pub(crate) fn restore_pair(&mut self, a: BlockPos, b: BlockPos) {
        self.layout = None;
        self.bus.restore(a, b);
    }

    /// Cut the pair `a` belongs to. Returns whether there was one.
    pub fn unpair_remote(&mut self, a: BlockPos) -> bool {
        self.layout = None;
        self.bus.unpair(a)
    }

    pub fn remote_partner(&self, a: BlockPos) -> Option<BlockPos> {
        self.bus.partner(a)
    }

    /// Every pair once, lower position first.
    pub fn remote_pairs(&self) -> Vec<(BlockPos, BlockPos)> {
        self.bus.pairs().collect()
    }

    /// Whether the block is a charging port.
    pub fn is_dock_block(&self, block: BlockId) -> bool {
        self.bus.is_dock_block(block)
    }

    /// Every charging port, in position order.
    pub fn dock_ports(&self) -> Vec<BlockPos> {
        let all = self.bus.positions();
        all.filter(|&p| self.bus.is_dock(p)).collect()
    }

    /// Joined charging ports, each pair once. A port whose block is not known yet does not count.
    pub fn dock_pairs(&self) -> Vec<(BlockPos, BlockPos)> {
        let dock = |p| self.bus.is_dock(p);
        self.bus
            .pairs()
            .filter(|&(a, b)| dock(a) || dock(b))
            .collect()
    }

    /// Whether `pos` holds a remote station.
    pub fn is_remote_station(&self, pos: BlockPos) -> bool {
        self.bus.is_remote(pos)
    }
}
