//! Extra wiring terminals owned by a host module (for example heaters). They
//! join every network build, so the host never has to rewire on its own and
//! discard the layout that makes a local cable edit possible.

use crate::Factory;
use mw_world::BlockPos;
use std::collections::BTreeSet;

impl Factory {
    /// Replace the set of extra terminals. The network is rebuilt only when the
    /// set changes; an equal set leaves wiring and the local-edit layout alone.
    pub fn set_extra_terminals(&mut self, terminals: &[BlockPos]) {
        let want: BTreeSet<BlockPos> = terminals.iter().copied().collect();
        if self.cables.extra.keys().copied().collect::<BTreeSet<_>>() == want {
            return;
        }
        self.cables.extra = want.into_iter().map(|p| (p, 0)).collect();
        let mut base = self.machines.positions();
        base.extend(self.power.positions());
        self.connect_cables(&base);
    }

    /// Grid node an extra terminal is attached to in the current network.
    pub fn extra_terminal_node(&self, pos: BlockPos) -> Option<usize> {
        self.cables.extra.get(&pos).copied()
    }
}
