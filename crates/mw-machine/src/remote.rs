//! Busbars and remote stations on a factory: registration, pairing and the
//! constant upkeep each live remote end draws from its own grid.

use crate::cables::{BusBlock, REMOTE_UPKEEP};
use crate::Factory;
use mw_power::{LoadReq, Port, Power, PowerClient, MAX_TIER};
use mw_world::{BlockId, BlockPos};
use std::sync::{Arc, Mutex};

/// One load per live remote end, on the same clock as every other consumer.
struct Upkeep(Arc<Mutex<Vec<usize>>>);

impl PowerClient for Upkeep {
    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        let nodes = self.0.lock().unwrap_or_else(|e| e.into_inner());
        nodes
            .iter()
            .map(|&node| LoadReq {
                id: 0,
                port: Port {
                    node,
                    tier: MAX_TIER,
                    width: 4,
                    seq: 0,
                },
                min_tier: 0,
                demand: REMOTE_UPKEEP,
            })
            .collect()
    }

    fn next_event_ms(&self, _now_ms: u64) -> Option<u64> {
        None
    }

    fn step(&mut self, _now_ms: u64, _granted: &[Power]) {}
}

impl Factory {
    /// Register a busbar line, relay, terminal or remote station block. The
    /// first remote station also puts the upkeep client on the plant.
    pub fn register_bus_block(&mut self, block: BlockId, kind: BusBlock) {
        self.cables.register_bus(block, kind);
        if kind == BusBlock::Remote && !self.cables.upkeep.installed {
            self.cables.upkeep.installed = true;
            let handle = self.cables.upkeep.handle();
            self.plant.add_client(Box::new(Upkeep(handle)));
        }
    }

    /// Pair two remote stations. The network is rebuilt at once so the link
    /// carries energy from the next settlement on.
    pub fn pair_remote(&mut self, a: BlockPos, b: BlockPos) -> Result<(), &'static str> {
        self.cables.pair_remote(a, b)?;
        self.rewire_all();
        Ok(())
    }

    /// Cut the link `a` belongs to. Returns whether there was one.
    pub fn unpair_remote(&mut self, a: BlockPos) -> bool {
        let cut = self.cables.unpair_remote(a);
        if cut {
            self.rewire_all();
        }
        cut
    }

    /// Charging ports that parted and ports that met. A pair may name ports whose blocks
    /// arrive later; it carries energy once both ends stand beside a cable.
    pub fn switch_docks(&mut self, parted: &[BlockPos], met: &[(BlockPos, BlockPos)]) {
        if parted.is_empty() && met.is_empty() {
            return;
        }
        for &a in parted {
            self.cables.unpair_remote(a);
        }
        for &(a, b) in met {
            self.cables.restore_pair(a, b);
        }
        self.rewire_all();
    }

    /// Flip the line switch at `pos` and rebuild the network at once; returns whether it is
    /// open now, `None` when no switch stands there.
    pub fn toggle_switch(&mut self, pos: BlockPos) -> Option<bool> {
        let open = self.cables.toggle_switch(pos)?;
        self.rewire_all();
        Some(open)
    }

    /// Flip the one-way valve at `pos` and rebuild the network at once; returns whether it is
    /// flipped now, `None` when no valve stands there.
    pub fn flip_diode(&mut self, pos: BlockPos) -> Option<bool> {
        let flipped = self.cables.flip_diode(pos)?;
        self.rewire_all();
        Some(flipped)
    }

    /// Hold these transformers open (`true`) or let them work, and rebuild the network once
    /// if any of them changed. A held one joins nothing until it is let go.
    pub fn hold_transformers(&mut self, which: impl IntoIterator<Item = (BlockPos, bool)>) {
        let mut changed = false;
        for (pos, held) in which {
            changed |= self.cables.hold_transformer(pos, held);
        }
        if changed {
            self.rewire_all();
        }
    }

    pub(crate) fn rewire_all(&mut self) {
        let mut all = self.machines.positions();
        all.extend(self.power.positions());
        self.connect_cables(&all);
    }
}
