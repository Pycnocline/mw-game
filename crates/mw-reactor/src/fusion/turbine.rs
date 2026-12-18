use crate::{
    bounded,
    codec::{Dec, DecodeError, Enc},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turbine {
    pub per_ml: u64,
    pub efficiency_pct: u64,
    pub port_cap: u64,
    // Energy available from the last milliliter, already removed from stock.
    credit_mu: u64,
}

pub const PLASMA_TURBINE: Turbine = Turbine::new(800, 90, 4_860);

impl Turbine {
    pub const fn new(per_ml: u64, efficiency_pct: u64, port_cap: u64) -> Self {
        Self {
            per_ml,
            efficiency_pct,
            port_cap,
            credit_mu: 0,
        }
    }
    pub fn credit_mu(&self) -> u64 {
        self.credit_mu
    }
    fn value(&self) -> Option<u64> {
        if self.efficiency_pct > 100 || self.port_cap == 0 {
            return None;
        }
        self.per_ml
            .checked_mul(self.efficiency_pct)?
            .checked_mul(10)
            .filter(|&v| v > 0)
    }
    pub fn advance(&mut self, dt_ms: u64, plasma_ml: u64) -> (u64, u64) {
        let Some(unit) = self.value() else {
            return (0, 0);
        };
        let cap = u128::from(self.port_cap) * u128::from(dt_ms);
        let available = u128::from(plasma_ml) * u128::from(unit) + u128::from(self.credit_mu);
        let output = bounded(available.min(cap));
        let used = output.saturating_sub(self.credit_mu).div_ceil(unit);
        self.credit_mu = (u128::from(used) * u128::from(unit) + u128::from(self.credit_mu)
            - u128::from(output)) as u64;
        (output, used)
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new(4);
        for v in [
            self.per_ml,
            self.efficiency_pct,
            self.port_cap,
            self.credit_mu,
        ] {
            e.word(v)
        }
        e.finish()
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut d = Dec::new(bytes, 4)?;
        let mut t = Self::new(d.word()?, d.word()?, d.word()?);
        t.credit_mu = d.word()?;
        if t.value().is_none_or(|v| t.credit_mu >= v) {
            return Err(DecodeError::Invalid);
        }
        d.finish()?;
        Ok(t)
    }
}
