//! Motor pumps on a power grid.
//!
//! The grid owner allocates and settles energy over time. This module only
//! describes the motor as a load and reads the allocation back as a
//! [`Power`] answer, so logistics never advances the grid clock itself.

use crate::pump::{Power, MOTOR_COST};
use mw_power::{Allocation, LoadReq, Port};

/// Where a motor plugs into the grid.
#[derive(Clone, Copy, Debug)]
pub struct MotorPort {
    pub port: Port,
    pub min_tier: u8,
}

impl MotorPort {
    /// The load to submit this allocation round. `id` is the caller's.
    pub fn load(&self, id: usize) -> LoadReq {
        LoadReq {
            id,
            port: self.port,
            min_tier: self.min_tier,
            demand: u64::from(MOTOR_COST),
        }
    }
}

/// One round's grant for one load. A grant pays for exactly one pulse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Granted {
    units: u64,
}

impl Granted {
    pub fn from_allocation(alloc: &Allocation, id: usize) -> Self {
        let units = alloc
            .loads
            .iter()
            .find(|r| r.id == id)
            .map_or(0, |r| r.granted);
        Self { units }
    }
}

impl Granted {
    /// A grant of `units` straight from a client's granted list.
    pub fn from_units(units: u64) -> Self {
        Self { units }
    }
}

impl Power for Granted {
    fn draw(&mut self, units: u32) -> bool {
        let need = u64::from(units);
        if self.units >= need {
            self.units -= need;
            true
        } else {
            false
        }
    }
}
