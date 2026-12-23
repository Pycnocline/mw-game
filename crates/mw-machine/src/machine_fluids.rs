//! The fluid side of a machine: tanks matched to a recipe by position, room held
//! for running batches, and the source gate for recipes that pump from the ground.

use crate::gate::{Gate, GateRef};
use crate::machine::{Block, Machine};
use crate::recipe::{FluidId, Recipe};
use mw_logistics::store::Tank;
use mw_world::BlockPos;
use std::sync::{Arc, RwLock};

impl Machine {
    /// Give the machine fluid tanks (ml). Empty tanks only; call once after `new`.
    pub fn with_tanks(mut self, inputs: &[u32], outputs: &[u32]) -> Self {
        let tank = |&c: &u32| Arc::new(RwLock::new(Tank::new(c)));
        self.tanks_in = inputs.iter().map(tank).collect();
        self.tanks_out = outputs.iter().map(tank).collect();
        self.reserved_out = vec![0; outputs.len()];
        self
    }

    /// 给机器设冷启动升温时间（毫秒）。
    pub fn with_warmup(mut self, ms: u64) -> Self {
        self.warmup_ms = ms;
        self
    }

    /// Connect source recipes to the world's gate, for the block at `pos`.
    pub fn set_gate(&mut self, gate: Gate, pos: BlockPos) {
        self.gate = Some(GateRef { gate, pos });
    }

    /// Detach any source gate bound to this machine.
    pub fn clear_gate(&mut self) {
        self.gate = None;
    }

    /// Whether a source gate is attached to this machine.
    pub fn has_gate(&self) -> bool {
        self.gate.is_some()
    }

    /// Fluids held now, for the caller to hand back when the machine is broken.
    pub fn fluids(&self) -> Vec<(FluidId, u32)> {
        let held = self.tanks_in.iter().chain(&self.tanks_out);
        let running = self.batches.iter().flat_map(|b| b.fluid_in.iter().copied());
        held.filter_map(|t| t.read().unwrap_or_else(|e| e.into_inner()).contents())
            .chain(running)
            .collect()
    }

    /// How many batches of `recipe` the tanks allow, or why none.
    pub(crate) fn fluid_limit(&self, recipe: &Recipe) -> Result<u64, Block> {
        let mut n = u64::MAX;
        for (i, &(f, k)) in recipe.fluids.inputs.iter().enumerate() {
            let have = match self
                .tanks_in
                .get(i)
                .and_then(|t| t.read().unwrap_or_else(|e| e.into_inner()).contents())
            {
                Some((tf, a)) if tf == f => a,
                _ => 0,
            };
            let fit = u64::from(have / k.max(1));
            if fit == 0 {
                return Err(Block::MissingFluid(f));
            }
            n = n.min(fit);
        }
        for (i, &(f, k)) in recipe.fluids.outputs.iter().enumerate() {
            let Some(tank) = self.tanks_out.get(i) else {
                return Err(Block::FluidFull(f));
            };
            let tank = tank.read().unwrap_or_else(|e| e.into_inner());
            if tank.contents().is_some_and(|(tf, _)| tf != f) {
                return Err(Block::FluidFull(f));
            }
            let room = tank.space().saturating_sub(self.reserved_out[i]);
            let fit = u64::from(room / k.max(1));
            if fit == 0 {
                return Err(Block::FluidFull(f));
            }
            n = n.min(fit);
        }
        Ok(n)
    }

    /// Start one batch on the tanks: draw inputs, hold output room, and return the
    /// outputs the batch will really deliver. A source recipe takes what the
    /// gate grants; without a gate it is unlimited. Room was checked for the
    /// full amount, so less always fits.
    pub(crate) fn take_fluids(&mut self, recipe: &Recipe) -> Vec<(FluidId, u32)> {
        for (i, &(_, k)) in recipe.fluids.inputs.iter().enumerate() {
            self.tanks_in[i]
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .drain(k);
        }
        let out: Vec<(FluidId, u32)> = match (&self.gate, recipe.fluids.source) {
            (Some(g), true) => recipe
                .fluids
                .outputs
                .iter()
                .map(|&(f, k)| {
                    let got = g
                        .gate
                        .write()
                        .unwrap_or_else(|e| e.into_inner())
                        .draw(g.pos, f, k)
                        .min(k);
                    (f, got)
                })
                .collect(),
            _ => recipe.fluids.outputs.clone(),
        };
        for (i, &(_, k)) in out.iter().enumerate() {
            self.reserved_out[i] += k;
        }
        out
    }
}
