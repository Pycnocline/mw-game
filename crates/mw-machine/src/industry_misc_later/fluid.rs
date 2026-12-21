//! The multi-fluid port and vented gas.

use crate::industry_misc::tank::{CompartmentTank, TankError};

/// A multi-fluid port (t1 to t4) on a compartment tank: it reaches every cell
/// and picks the cell by the kind of fluid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MultiPort {
    tier: u8,
}

impl MultiPort {
    /// A port of `tier`; `None` outside t1 to t4.
    pub fn new(tier: u8) -> Option<Self> {
        (1..=4).contains(&tier).then_some(Self { tier })
    }

    /// Block id of this port.
    pub fn block_id(&self) -> String {
        format!("base:port_fluid_multi_t{}", self.tier)
    }

    /// Puts `ml` of `fluid` into the cell the tank picks for it; returns the cell.
    pub fn store(
        &self,
        tank: &mut CompartmentTank,
        fluid: &str,
        ml: u64,
    ) -> Result<usize, TankError> {
        let cell = tank.reserve(fluid, ml)?;
        tank.fill(cell, ml)?;
        Ok(cell)
    }

    /// Takes up to `ml` of `fluid` from every cell that holds it, in cell order;
    /// returns what it took.
    pub fn take(&self, tank: &mut CompartmentTank, fluid: &str, ml: u64) -> u64 {
        let mut left = ml;
        let mut cell = 0;
        while let Some((held, _)) = tank.volumes(cell) {
            if tank.fluid(cell) == Some(fluid) {
                let part = held.min(left);
                if part > 0 && tank.drain(cell, part).is_ok() {
                    left -= part;
                }
            }
            cell += 1;
        }
        ml - left
    }
}

/// Vented gas such as oxygen, a loss line of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VentLoss {
    vented_ml: u64,
}

impl VentLoss {
    /// Vents up to `ml` from `tank`; returns what left.
    pub fn vent(&mut self, tank: &mut u64, ml: u64) -> u64 {
        let out = ml.min(*tank);
        *tank -= out;
        self.vented_ml += out;
        out
    }

    /// Total vented, in millilitres.
    pub fn vented_ml(&self) -> u64 {
        self.vented_ml
    }
}
