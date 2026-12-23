//! Gate on source recipes: a recipe marked `source` pulls its fluid from the
//! ground, so the world decides how much is really there.
//!
//! The machine crate knows nothing about fields or ledgers. The session supplies
//! a [`SourceGate`]; the machine asks it once per batch, when the batch starts,
//! and the batch yields what the gate granted, possibly nothing.

use crate::recipe::FluidId;
use mw_world::BlockPos;
use std::fmt;
use std::sync::{Arc, RwLock};

pub trait SourceGate: Send + Sync {
    /// Take up to `wanted` millilitres of `fluid` at `pos`. Returns what was
    /// really drawn, `0..=wanted`.
    fn draw(&mut self, pos: BlockPos, fluid: FluidId, wanted: u32) -> u32;
}

/// A gate shared by every machine of a factory.
pub type Gate = Arc<RwLock<dyn SourceGate>>;

/// A machine's link to the gate and its own block position. Opaque to `Debug` and
/// equal to any other, so machine state compares by what it holds.
#[derive(Clone)]
pub(crate) struct GateRef {
    pub(crate) gate: Gate,
    pub(crate) pos: BlockPos,
}

impl fmt::Debug for GateRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("GateRef")
    }
}

impl PartialEq for GateRef {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for GateRef {}

impl crate::entities::BlockEntities {
    /// Connect only machines with output fluid tanks (well/pump candidates),
    /// leaving dry machines un-gated so they stay eligible for parallel windows.
    pub fn set_source_gate(&mut self, plant: &mut crate::Plant, gate: Gate) {
        for (&pos, &id) in &self.at {
            if !plant.machine(id).tanks_out.is_empty() {
                plant.machine_mut(id).set_gate(gate.clone(), pos);
            }
        }
        self.source_gate = Some(gate);
    }

    /// Attach a source gate to the machine at `pos` (and keep it on rebuilds at `pos`).
    pub fn set_gate_at(&mut self, plant: &mut crate::Plant, pos: BlockPos, gate: Gate) -> bool {
        self.gates.insert(pos, gate.clone());
        let Some(id) = self.machine_at(pos) else {
            return false;
        };
        plant.machine_mut(id).set_gate(gate, pos);
        true
    }

    /// Remove any per-position source gate at `pos`.
    pub fn clear_gate_at(&mut self, plant: &mut crate::Plant, pos: BlockPos) -> bool {
        let had = self.gates.remove(&pos).is_some();
        let Some(id) = self.machine_at(pos) else {
            return had;
        };
        plant.machine_mut(id).clear_gate();
        true
    }
}

impl crate::Factory {
    /// Hand the world's source gate only to machines with fluid output tanks.
    pub fn set_source_gate(&mut self, gate: Gate) {
        self.machines.set_source_gate(&mut self.plant, gate);
    }

    /// Hand a source gate only to the machine at `pos` (persisted across rebuilds at `pos`).
    pub fn set_gate_at(&mut self, pos: BlockPos, gate: Gate) -> bool {
        self.machines.set_gate_at(&mut self.plant, pos, gate)
    }

    /// Clear any per-position source gate at `pos`.
    pub fn clear_gate_at(&mut self, pos: BlockPos) -> bool {
        self.machines.clear_gate_at(&mut self.plant, pos)
    }

    /// Advance on the caller's page executor and return aggregated
    /// [`crate::plant::ParallelStats`] across all sunlight segments.
    pub fn tick_to_parallel(
        &mut self,
        target_ms: u64,
        pool: &impl mw_power::PageExecutor,
        page_size: usize,
    ) -> Result<crate::plant::ParallelStats, &'static str> {
        if page_size == 0 || target_ms < self.plant.now_ms() {
            return Err("invalid target or page size");
        }
        let mut total = crate::plant::ParallelStats::default();
        self.tick_segments(target_ms, |plant, next| {
            let stats = plant.advance_parallel(next, pool, page_size)?;
            total.add(stats);
            Ok(())
        })?;
        Ok(total)
    }
}
