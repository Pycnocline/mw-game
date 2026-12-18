use crate::codec::{Dec, DecodeError, Enc};
use crate::{bounded, heat_of, milli_heat, Burn, Fuel, InsertError, Mu, Units};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GenSpec {
    pub max_out: Units,
    pub efficiency_pct: u64,
    pub accepts: &'static [Burn],
}

pub const FUEL_GEN_T1: GenSpec = GenSpec {
    max_out: 30,
    efficiency_pct: 60,
    accepts: &[Burn::Liquid],
};
pub const GAS_GEN_T1: GenSpec = GenSpec {
    accepts: &[Burn::Gas],
    ..FUEL_GEN_T1
};
pub const FUEL_GEN_T2: GenSpec = GenSpec {
    max_out: 90,
    ..FUEL_GEN_T1
};
pub const LARGE_COMBUSTOR_PORT: GenSpec = GenSpec {
    max_out: 270,
    efficiency_pct: 80,
    accepts: &[Burn::Liquid, Burn::Gas],
};
const SPECS: [GenSpec; 4] = [FUEL_GEN_T1, GAS_GEN_T1, FUEL_GEN_T2, LARGE_COMBUSTOR_PORT];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Generator {
    spec: GenSpec,
    heat: u64,
    buffer_x100: u64,
}

impl Generator {
    pub fn new(spec: GenSpec) -> Self {
        assert!(SPECS.contains(&spec), "unknown generator preset");
        Self {
            spec,
            heat: 0,
            buffer_x100: 0,
        }
    }
    pub fn insert(&mut self, fuel: &Fuel, n: u64) -> Result<(), InsertError> {
        if heat_of(fuel.id) != Some(fuel) {
            return Err(InsertError::NotFuel);
        }
        if !self.spec.accepts.contains(&fuel.burn) {
            return Err(InsertError::WrongClass);
        }
        self.heat = self.heat.saturating_add(milli_heat(fuel, n));
        Ok(())
    }
    pub fn heat_milli(&self) -> u64 {
        self.heat
    }
    pub fn buffer_mu(&self) -> Mu {
        self.buffer_x100 / 100
    }
    pub fn buffer_x100(&self) -> u64 {
        self.buffer_x100
    }
    /// Explicitly stage up to one second of output for a pending switch.
    /// Normal idle ticks never refill the buffer or burn fuel.
    pub fn prime_buffer(&mut self) -> u64 {
        let capacity = self.spec.max_out * 100_000;
        let used = self
            .heat
            .min((capacity - self.buffer_x100) / self.spec.efficiency_pct);
        self.heat -= used;
        self.buffer_x100 += used * self.spec.efficiency_pct;
        used
    }
    pub fn advance(&mut self, dt_ms: u64, load_units_s: u64) -> (Mu, u64) {
        let eff = u128::from(self.spec.efficiency_pct);
        let want = u128::from(load_units_s.min(self.spec.max_out)) * u128::from(dt_ms);
        let buffer = u128::from(self.buffer_x100);
        let available = u128::from(self.heat) * eff + buffer;
        let out = bounded(want.min(available / 100));
        let cost = u128::from(out) * 100;
        let burnt = cost.saturating_sub(buffer).div_ceil(eff);
        self.buffer_x100 = (buffer + burnt * eff - cost) as u64;
        self.heat -= burnt as u64;
        (out, burnt as u64)
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new(1);
        e.byte(SPECS.iter().position(|s| s == &self.spec).unwrap() as u8);
        e.word(self.heat);
        e.word(self.buffer_x100);
        e.finish()
    }
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        let mut d = Dec::new(b, 1)?;
        let spec = *SPECS.get(d.byte()? as usize).ok_or(DecodeError::Invalid)?;
        let heat = d.word()?;
        let buffer_x100 = d.word()?;
        if buffer_x100 > spec.max_out * 100_000 {
            return Err(DecodeError::Invalid);
        }
        d.finish()?;
        Ok(Self {
            spec,
            heat,
            buffer_x100,
        })
    }
}
