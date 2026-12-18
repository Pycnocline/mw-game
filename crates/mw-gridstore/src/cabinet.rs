use crate::{
    codec::{Dec, DecodeError, Enc},
    port_cap, Mu, Units,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CabinetSpec {
    pub tier: u8,
    pub capacity_units: u64,
    pub port_width: u8,
}
pub const CABINETS: [CabinetSpec; 3] = [
    CabinetSpec {
        tier: 1,
        capacity_units: 50_000,
        port_width: 1,
    },
    CabinetSpec {
        tier: 2,
        capacity_units: 400_000,
        port_width: 1,
    },
    CabinetSpec {
        tier: 3,
        capacity_units: 3_000_000,
        port_width: 2,
    },
];
pub const CELLS: [u64; 3] = [2_000, 16_000, 120_000];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    pub capacity_units: u64,
    pub stored_mu: Mu,
}

impl Cell {
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new(1);
        e.word(self.capacity_units);
        e.word(self.stored_mu);
        e.finish()
    }
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        let mut d = Dec::new(b, 1)?;
        let capacity_units = d.word()?;
        let stored_mu = d.word()?;
        if !CELLS.contains(&capacity_units) || stored_mu > capacity_units * 1000 {
            return Err(DecodeError::Invalid);
        }
        d.finish()?;
        Ok(Self {
            capacity_units,
            stored_mu,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cabinet {
    spec: CabinetSpec,
    stored_mu: Mu,
}
impl Cabinet {
    pub fn new(spec: CabinetSpec) -> Self {
        assert!(CABINETS.contains(&spec), "unknown cabinet preset");
        Self { spec, stored_mu: 0 }
    }
    pub fn port_cap(&self) -> Units {
        port_cap(self.spec.tier, self.spec.port_width)
    }
    pub fn stored_mu(&self) -> Mu {
        self.stored_mu
    }
    pub fn set_stored_mu(&mut self, mu: Mu) {
        self.stored_mu = mu.min(self.spec.capacity_units * 1000)
    }
    /// Single-millisecond transfer via the grid port.
    pub fn charge(&mut self, mu: Mu) -> Mu {
        self.transfer(1, mu, true)
    }
    pub fn discharge(&mut self, mu: Mu) -> Mu {
        self.transfer(1, mu, false)
    }
    /// Aggregate offer over dt_ms with no intervening withdrawals.
    pub fn transfer(&mut self, dt_ms: u64, mu: Mu, charge: bool) -> Mu {
        let offered = mu.min(self.port_cap().saturating_mul(dt_ms));
        if charge {
            let accepted = offered.min(self.spec.capacity_units * 1000 - self.stored_mu);
            self.stored_mu += accepted;
            accepted
        } else {
            let taken = offered.min(self.stored_mu);
            self.stored_mu -= taken;
            taken
        }
    }
    pub fn fill_cell(&mut self, cell: &mut Cell) -> Mu {
        let room = cell
            .capacity_units
            .saturating_mul(1000)
            .saturating_sub(cell.stored_mu);
        let taken = room.min(self.stored_mu);
        self.stored_mu -= taken;
        cell.stored_mu += taken;
        taken
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new(2);
        e.byte(self.spec.tier);
        e.word(self.stored_mu);
        e.finish()
    }
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        let mut d = Dec::new(b, 2)?;
        let tier = d.byte()?;
        let spec = *CABINETS
            .iter()
            .find(|s| s.tier == tier)
            .ok_or(DecodeError::Invalid)?;
        let stored_mu = d.word()?;
        if stored_mu > spec.capacity_units * 1000 {
            return Err(DecodeError::Invalid);
        }
        d.finish()?;
        Ok(Self { spec, stored_mu })
    }
}
