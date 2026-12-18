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
