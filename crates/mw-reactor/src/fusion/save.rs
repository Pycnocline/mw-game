use super::*;
use crate::codec::{Dec, DecodeError, Enc};

impl Ring {
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new(3);
        e.byte(self.gen as u8);
        e.byte(self.state as u8);
        let r = self.recipe;
        for v in [
            r.in_a_ml,
            r.in_b_ml,
            r.time_ms,
            r.plasma_ml,
            self.buffer,
            self.progress_mu as u64,
            (self.progress_mu >> 64) as u64,
        ] {
            e.word(v)
        }
        e.finish()
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut d = Dec::new(bytes, 3)?;
        let gen = d.byte()? as usize;
        let state = match d.byte()? {
            0 => RingState::Charging,
            1 => RingState::Running,
            2 => RingState::Paused,
            _ => return Err(DecodeError::Invalid),
        };
        let recipe = Recipe {
            in_a_ml: d.word()?,
            in_b_ml: d.word()?,
            time_ms: d.word()?,
            plasma_ml: d.word()?,
        };
        let mut ring = Self::try_new(gen, recipe)?;
        ring.state = state;
        ring.buffer = d.word()?;
        ring.progress_mu = u128::from(d.word()?) | (u128::from(d.word()?) << 64);
        let spec = RINGS[gen];
        let valid = match state {
            RingState::Charging => ring.buffer < spec.start_mu && ring.progress_mu == 0,
            RingState::Running => (spec.start_mu..=spec.buffer_max_mu).contains(&ring.buffer),
            RingState::Paused => ring.buffer == spec.start_mu,
        };
        if !valid || ring.progress_mu >= u128::from(recipe.time_ms) * u128::from(spec.upkeep) {
            return Err(DecodeError::Invalid);
        }
        d.finish()?;
        Ok(ring)
    }
}
