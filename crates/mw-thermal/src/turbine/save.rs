use super::*;
use crate::codec::{Dec, DecodeError, Enc};
impl Turbine {
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new(5);
        // 整机机组的固定叶轮排在普通叶轮后面。
        let kind = ROTORS.iter().position(|r| *r == self.rotor);
        e.byte(kind.unwrap_or(ROTORS.len()) as u8);
        for v in [
            self.run_ms,
            self.energy_x2000,
            self.inlet,
            self.steam,
            self.water,
        ] {
            e.word(v)
        }
        e.byte(self.superheat.is_some() as u8);
        if let Some(s) = self.superheat {
            e.word(s.boost_permille);
            e.word(s.extra_heat_per_ml)
        }
        e.finish()
    }
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        let mut d = Dec::new(b, 5)?;
        let kind = usize::from(d.byte()?);
        let rotor = match ROTORS.get(kind) {
            Some(r) => *r,
            None if kind == ROTORS.len() => GRAND_ROTOR,
            None => return Err(DecodeError::Invalid),
        };
        let run_ms = d.word()?;
        let energy_x2000 = d.word()?;
        let inlet = d.word()?;
        let steam = d.word()?;
        let water = d.word()?;
        if energy_x2000 >= 2000 || inlet >= 1000 || steam >= 1000 || water >= 10_000 {
            return Err(DecodeError::Invalid);
        }
        let superheat = if d.flag()? {
            Some(SuperheatSpec {
                boost_permille: d.word()?,
                extra_heat_per_ml: d.word()?,
            })
        } else {
            None
        };
        d.finish()?;
        Ok(Self {
            rotor,
            run_ms,
            energy_x2000,
            inlet,
            steam,
            water,
            superheat,
        })
    }
}
