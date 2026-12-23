//! Structural equality of machines, kept apart from the machine's own rules.

use crate::machine::Machine;
use mw_logistics::client::Shared;
use mw_logistics::store::Tank;

fn tanks_eq(a: &[Shared<Tank>], b: &[Shared<Tank>]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            std::sync::Arc::ptr_eq(x, y)
                || *x.read().unwrap_or_else(|e| e.into_inner())
                    == *y.read().unwrap_or_else(|e| e.into_inner())
        })
}

impl PartialEq for Machine {
    fn eq(&self, other: &Self) -> bool {
        self.recipe_block == other.recipe_block
            && self.tier == other.tier
            && self.slots == other.slots
            && self.bulk == other.bulk
            && self.port == other.port
            && self.input == other.input
            && self.output == other.output
            && tanks_eq(&self.tanks_in, &other.tanks_in)
            && tanks_eq(&self.tanks_out, &other.tanks_out)
            && self.reserved_out == other.reserved_out
            && self.gate == other.gate
            && self.order == other.order
            && self.choice == other.choice
            && self.faces == other.faces
            && self.batches == other.batches
            && self.next_seq == other.next_seq
            && self.energy_used == other.energy_used
            && self.last_wait == other.last_wait
            && self.turn == other.turn
            && self.warm_half_ms == other.warm_half_ms
            && self.world_input == other.world_input
            && self.world_blocked == other.world_blocked
            && self.controlled == other.controlled
            && self.valve_open == other.valve_open
            && self.signal_open == other.signal_open
            && self.paused == other.paused
            && self.unserved == other.unserved
    }
}

impl Eq for Machine {}
