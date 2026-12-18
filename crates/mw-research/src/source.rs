use crate::{
    codec::{Dec, Enc},
    DecodeError,
};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rod {
    pub initial: u32,
    pub half_life_ms: u64,
    pub inserted_ms: u64,
}

impl Rod {
    pub fn intensity(&self, now_ms: u64) -> u32 {
        let Some(age) = now_ms.checked_sub(self.inserted_ms) else {
            return 0;
        };
        let Some(periods) = age.checked_div(self.half_life_ms) else {
            return 0;
        };
        self.initial
            .checked_shr(periods.min(32) as u32)
            .unwrap_or(0)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Chamber {
    rods: BTreeMap<usize, Rod>,
    next: usize,
}

impl Chamber {
    pub fn new() -> Self {
        Self::default()
    }

    /// Stable indices; invalid zero periods and index exhaustion return usize::MAX.
    pub fn insert(&mut self, rod: Rod) -> usize {
        if rod.half_life_ms == 0 || self.next == usize::MAX {
            return usize::MAX;
        }
        let slot = self.next;
        self.next += 1;
        self.rods.insert(slot, rod);
        slot
    }

    pub fn remove(&mut self, index: usize) -> Option<Rod> {
        self.rods.remove(&index)
    }

    pub fn intensity(&self, now_ms: u64) -> u64 {
        self.rods
            .values()
            .map(|rod| u64::from(rod.intensity(now_ms)))
            .fold(0, u64::saturating_add)
    }

    /// Forecast relative to now. Aggregate simultaneous changes before checking
    /// the threshold, including insertions dated later than this query.
    pub fn below_at(&self, now_ms: u64, required: u64) -> Option<u64> {
        if required == 0 {
            return None;
        }
        let mut total = i128::from(self.intensity(now_ms));
        if total < i128::from(required) {
            return Some(now_ms);
        }
        let mut changes: BTreeMap<u64, i128> = BTreeMap::new();
        for rod in self.rods.values() {
            let mut level = i128::from(rod.initial);
            let mut at = rod.inserted_ms;
            if at > now_ms {
                *changes.entry(at).or_default() += level;
            }
            while level > 0 {
                let Some(next) = at.checked_add(rod.half_life_ms) else {
                    break;
                };
                at = next;
                if at > now_ms {
                    *changes.entry(at).or_default() += (level >> 1) - level;
                }
                level >>= 1;
            }
        }
        for (at, delta) in changes {
            total += delta;
            if total < i128::from(required) {
                return Some(at);
            }
        }
        None
    }

    /// Count starts, including now but excluding the first insufficient instant.
    pub fn batches_left(&self, now_ms: u64, required: u64, batch_ms: u64) -> u64 {
        if batch_ms == 0 {
            return 0;
        }
        match self.below_at(now_ms, required) {
            Some(at) => (at - now_ms).div_ceil(batch_ms),
            None => u64::MAX,
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut w = Enc::new(b'C');
        w.word(self.next as u64);
        w.word(self.rods.len() as u64);
        for (&index, rod) in &self.rods {
            w.word(index as u64);
            w.int(rod.initial);
            w.word(rod.half_life_ms);
            w.word(rod.inserted_ms);
        }
        w.finish()
    }

    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Dec::new(b, b'C')?;
        let next = usize::try_from(r.word()?).map_err(|_| DecodeError::Invalid)?;
        let mut rods = BTreeMap::new();
        for _ in 0..r.word()? {
            let i = usize::try_from(r.word()?).map_err(|_| DecodeError::Invalid)?;
            let rod = Rod {
                initial: r.int()?,
                half_life_ms: r.word()?,
                inserted_ms: r.word()?,
            };
            if rod.half_life_ms == 0
                || i >= next
                || rods.last_key_value().is_some_and(|(&prev, _)| prev >= i)
            {
                return Err(DecodeError::Invalid);
            }
            rods.insert(i, rod);
        }
        r.finish()?;
        Ok(Self { rods, next })
    }
}
