//! Look variants of blocks (see `mw_world::glow`): another look of a block is the same machine,
//! generator or store, and swapping looks in place is not a change.

use crate::factory::Factory;
use mw_world::BlockId;

impl Factory {
    /// Let `variant` be another look of `base` in every registry: a machine, generator or store at a
    /// variant block is the same one, and swapping base and variant in place is not a change
    /// (see [`Self::is_look_swap`]).
    pub fn alias_block(&mut self, base: BlockId, variant: BlockId) {
        self.machines.alias(base, variant);
        self.power.alias(base, variant);
        self.cables.alias_drive(base, variant);
        self.glow.insert(variant, base);
    }

    /// The base block of a look variant (the block itself when it is not a variant).
    pub fn base_block(&self, id: BlockId) -> BlockId {
        self.glow.get(&id).copied().unwrap_or(id)
    }

    /// Whether a block change only swaps one look of a block for another.
    pub fn is_look_swap(&self, old: BlockId, new: BlockId) -> bool {
        // 每个方块改动都要问一次，所以每边只查一次表。
        let (a, b) = (self.glow.get(&old), self.glow.get(&new));
        old != new
            && (a.is_some() || b.is_some())
            && a.unwrap_or(&old) == b.unwrap_or(&new)
            // 多格机器转向后占的格子变了，要重新接线。
            && self.machines.bodies.same(old, new)
    }
}
