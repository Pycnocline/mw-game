use super::*;
use crate::codec::{Dec, DecodeError, Enc};
impl Station {
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new(4);
        e.word(self.max_water);
        e.word(self.head.into());
        e.byte(self.policy as u8);
        e.byte(self.broken as u8);
        e.word(self.anchor_head.into());
        e.word(self.anchor_ticks as u64);
        e.word((self.anchor_ticks >> 64) as u64);
        for n in self.units {
            e.word(n.into())
        }
        e.finish()
    }
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        let mut d = Dec::new(b, 4)?;
        let max_water = d.word()?;
        let head = u32::try_from(d.word()?).map_err(|_| DecodeError::Invalid)?;
        let policy = if d.flag()? {
            HeadPolicy::BookKeep
        } else {
            HeadPolicy::Recompute
        };
        let broken = d.flag()?;
        let anchor_head = u32::try_from(d.word()?).map_err(|_| DecodeError::Invalid)?;
        let anchor_ticks = u128::from(d.word()?) | (u128::from(d.word()?) << 64);
        let mut units = [0; 4];
        for n in &mut units {
            *n = u32::try_from(d.word()?).map_err(|_| DecodeError::Invalid)?
        }
        if anchor_head == 0
            || anchor_ticks > i64::MAX as u128 * SCALE
            || anchor_ticks > u128::from(max_water) * u128::from(anchor_head) * 9000 * SCALE
            || policy == HeadPolicy::BookKeep && anchor_head != head.max(1)
        {
            return Err(DecodeError::Invalid);
        }
        d.finish()?;
        Ok(Self {
            max_water,
            head,
            policy,
            broken,
            anchor_head,
            anchor_ticks,
            units,
        })
    }
}
