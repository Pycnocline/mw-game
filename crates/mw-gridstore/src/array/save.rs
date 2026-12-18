use super::*;
use crate::codec::{Dec, DecodeError, Enc};
impl Array {
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new(3);
        e.byte(self.shell);
        e.byte(self.broken as u8);
        e.word(self.stored);
        for v in self.counts.into_iter().chain(self.ports) {
            e.word(v.into())
        }
        e.finish()
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut d = Dec::new(bytes, 3)?;
        let shell = d.byte()?;
        if shell > 7 {
            return Err(DecodeError::Invalid);
        }
        let mut a = Self::new(shell);
        a.broken = d.flag()?;
        a.stored = d.word()?;
        for v in a.counts.iter_mut().chain(&mut a.ports) {
            *v = u32::try_from(d.word()?).map_err(|_| DecodeError::Invalid)?;
        }
        let mut capacity = 0u128;
        for (s, n) in UNITS.iter().zip(a.counts) {
            if n > 0 && s.min_shell > shell {
                return Err(DecodeError::Invalid);
            }
            capacity += u128::from(n) * u128::from(s.capacity_units) * 1000;
        }
        if capacity > u128::from(u64::MAX) || capacity < u128::from(a.stored) {
            return Err(DecodeError::Invalid);
        }
        d.finish()?;
        Ok(a)
    }
}
