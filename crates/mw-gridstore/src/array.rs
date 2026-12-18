use crate::{port_cap, Mu, Units};
mod flow;
mod save;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitSpec {
    pub id: &'static str,
    pub min_shell: u8,
    pub capacity_units: u64,
    pub leak: Units,
}
pub const UNITS: [UnitSpec; 3] = [
    UnitSpec {
        id: "array_cell_t3",
        min_shell: 3,
        capacity_units: 2_000_000,
        leak: 1,
    },
    UnitSpec {
        id: "array_cell_t5",
        min_shell: 5,
        capacity_units: 20_000_000,
        leak: 5,
    },
    UnitSpec {
        id: "array_cell_t7",
        min_shell: 7,
        capacity_units: 200_000_000,
        leak: 20,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrayError {
    ShellTooLow { need: u8 },
    PortTierMismatch,
    Broken,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Array {
    shell: u8,
    counts: [u32; 3],
    ports: [u32; 8],
    stored: Mu,
    broken: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArrayView {
    pub capacity_mu: Mu,
    pub stored_mu: Mu,
    pub max_charge: Units,
    pub max_discharge: Units,
    pub leak_per_hour: u64,
    pub hold_ms_full: Option<u64>,
    pub net_per_s: i64,
    pub time_to_full_or_empty_ms: Option<u64>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ArrayStep {
    pub charged_mu: Mu,
    pub discharged_mu: Mu,
    pub leaked_mu: Mu,
    pub passed_through_mu: Mu,
}

impl Array {
    pub fn new(shell_tier: u8) -> Self {
        Self {
            shell: shell_tier.min(7),
            counts: [0; 3],
            ports: [0; 8],
            stored: 0,
            broken: false,
        }
    }
    pub fn add_unit(&mut self, unit: usize) -> Result<(), ArrayError> {
        let spec = UNITS.get(unit).ok_or(ArrayError::Broken)?;
        if self.broken {
            return Err(ArrayError::Broken);
        }
        if spec.min_shell > self.shell {
            return Err(ArrayError::ShellTooLow {
                need: spec.min_shell,
            });
        }
        self.capacity_mu()
            .checked_add(spec.capacity_units * 1000)
            .ok_or(ArrayError::Broken)?;
        self.counts[unit] = self.counts[unit].checked_add(1).ok_or(ArrayError::Broken)?;
        Ok(())
    }
    pub fn add_port(&mut self, tier: u8, width: u8) -> Result<(), ArrayError> {
        self.connect_port(tier, width, tier)
    }
    pub fn connect_port(
        &mut self,
        tier: u8,
        width: u8,
        segment_tier: u8,
    ) -> Result<(), ArrayError> {
        if self.broken {
            return Err(ArrayError::Broken);
        }
        if port_cap(tier, width) == 0 || tier != segment_tier {
            return Err(ArrayError::PortTierMismatch);
        }
        let w = &mut self.ports[tier as usize];
        *w = w.checked_add(u32::from(width)).ok_or(ArrayError::Broken)?;
        Ok(())
    }
    pub fn set_broken(&mut self, broken: bool) {
        self.broken = broken
    }
    pub fn set_stored_mu(&mut self, mu: Mu) {
        self.stored = mu.min(self.capacity_mu())
    }
    pub fn stored_mu(&self) -> Mu {
        self.stored
    }
    pub fn capacity_mu(&self) -> Mu {
        UNITS
            .iter()
            .zip(self.counts)
            .map(|(s, n)| s.capacity_units * 1000 * u64::from(n))
            .sum()
    }
    fn leak(&self) -> Units {
        UNITS
            .iter()
            .zip(self.counts)
            .map(|(s, n)| s.leak * u64::from(n))
            .sum()
    }
    fn power(&self) -> Units {
        if self.broken {
            return 0;
        }
        self.ports
            .iter()
            .enumerate()
            .map(|(t, &n)| crate::rated(t as u8) * u64::from(n))
            .sum()
    }
}
