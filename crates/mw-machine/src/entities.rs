//! Machines as block entities: world block changes create and remove machines.

use crate::gate::Gate;
use crate::inventory::Inventory;
use crate::machine::Machine;
use crate::plant::Plant;
use crate::recipe::{FluidId, ItemId};
use crate::state::MachineState;
use mw_power::Port;
use mw_world::{BlockId, BlockPos, WorldEvent};
use std::collections::BTreeMap;
use std::sync::{Arc, Weak};

/// What a machine block becomes when placed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineKind {
    pub tier: u8,
    pub slots: usize,
    pub width: u8,
    pub input_cap: u32,
    pub output_cap: u32,
    /// Fluid tank capacities in millilitres, by recipe position.
    pub tanks_in: Vec<u32>,
    pub tanks_out: Vec<u32>,
}

/// Items returned to the player when a machine block is broken or replaced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dropped {
    pub pos: BlockPos,
    pub items: Vec<(ItemId, u32)>,
    /// Fluid left in tanks and running batches, in millilitres. Spilled, not stored.
    pub fluids: Vec<(FluidId, u32)>,
}

/// Maps block positions to machine ids in a [`Plant`]. Ids stay valid until the
/// block goes away, so the GUI and logistics can hold them.
#[derive(Default)]
pub struct BlockEntities {
    layout: Arc<()>,
    kinds: BTreeMap<BlockId, MachineKind>,
    at: BTreeMap<BlockPos, usize>,
    next_port_seq: u32,
    /// Saved state waiting for the machine block at that position to appear.
    parked: BTreeMap<BlockPos, MachineState>,
    gate: Option<Gate>,
}

impl BlockEntities {
    pub(crate) fn layout_token(&self) -> Weak<()> {
        Arc::downgrade(&self.layout)
    }

    pub(crate) fn has_parked(&self, pos: BlockPos) -> bool {
        self.parked.contains_key(&pos)
    }

    pub fn register(&mut self, block: BlockId, kind: MachineKind) {
        self.layout = Arc::default();
        self.kinds.insert(block, kind);
    }

    /// Connect every machine, now and later, to the world's source gate.
    pub fn set_gate(&mut self, plant: &mut Plant, gate: Gate) {
        for (&pos, &id) in &self.at {
            plant.machine_mut(id).set_gate(gate.clone(), pos);
        }
        self.gate = Some(gate);
    }

    pub fn is_machine(&self, block: BlockId) -> bool {
        self.kinds.contains_key(&block)
    }

    pub fn machine_at(&self, pos: BlockPos) -> Option<usize> {
        self.at.get(&pos).copied()
    }

    /// Saved state for positions whose machine does not exist yet.
    pub fn parked(&self) -> impl Iterator<Item = (&BlockPos, &MachineState)> {
        self.parked.iter()
    }

    /// Keep saved state for the machine that will be created at `pos`.
    pub fn park(&mut self, pos: BlockPos, state: MachineState) {
        self.parked.insert(pos, state);
    }

    /// Positions of all machine blocks, ascending. Pass them to
    /// [`crate::CableMap::network`] as terminals.
    pub fn positions(&self) -> Vec<BlockPos> {
        self.at.keys().copied().collect()
    }

    /// Move every machine to its node in a rebuilt network, then install the
    /// network. Batches, stock and fuel are untouched.
    pub fn rewire(&self, plant: &mut Plant, net: &crate::Network) {
        for (pos, &id) in &self.at {
            if let Some(&node) = net.attach.get(pos) {
                plant.set_machine_node(id, node);
            }
        }
        plant.grid_mut().set_network(net.nodes, net.links.clone());
    }

    /// Apply world events in order. `node_of` says which grid node a block position
    /// connects to, which the cable adapter provides.
    pub fn sync(
        &mut self,
        plant: &mut Plant,
        node_of: impl Fn(BlockPos) -> usize,
        events: &[WorldEvent],
    ) -> Vec<Dropped> {
        self.layout = Arc::default();
        let mut dropped = Vec::new();
        for event in events {
            let WorldEvent::BlockChanged { pos, old, new } = *event else {
                continue;
            };
            let saved = self.parked.remove(&pos);
            if self.kinds.contains_key(&old) {
                if let Some(machine) = self.at.remove(&pos).and_then(|id| plant.remove_machine(id))
                {
                    dropped.push(Dropped {
                        pos,
                        fluids: machine.fluids(),
                        items: machine.dismantle(),
                    });
                }
            }
            if let Some(kind) = self.kinds.get(&new) {
                let port = Port {
                    node: node_of(pos),
                    tier: kind.tier,
                    width: kind.width,
                    seq: self.next_port_seq,
                };
                self.next_port_seq += 1;
                let machine = Machine::new(
                    kind.tier,
                    kind.slots,
                    port,
                    Inventory::new(kind.input_cap),
                    Inventory::new(kind.output_cap),
                )
                .with_tanks(&kind.tanks_in, &kind.tanks_out);
                let mut machine = machine;
                if let Some(g) = &self.gate {
                    machine.set_gate(g.clone(), pos);
                }
                let id = plant.add_machine(machine);
                if let Some(state) = saved {
                    plant.machine_mut(id).restore(state);
                }
                self.at.insert(pos, id);
            }
        }
        dropped
    }
}
