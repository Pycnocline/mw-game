use crate::{
    codec::{Dec, Enc},
    DecodeError,
};

pub const START: u32 = 10;
pub const NEED: u32 = 40;
pub const CAP_T2: u32 = 160;
pub const DOUBLE_MS: u64 = 30_000;
pub const HALVE_MS: u64 = 60_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vat {
    cap: u32,
    colony: u32,
    starving: bool,
    elapsed_ms: u64,
}

impl Vat {
    pub fn new(cap: u32) -> Self {
        Self {
            cap,
            colony: 0,
            starving: false,
            elapsed_ms: 0,
        }
    }

    pub fn inoculate(&mut self) -> bool {
        if self.colony > 0 || self.cap < START {
            return false;
        }
        self.colony = START;
        true
    }

    pub fn advance(&mut self, dt_ms: u64, fed: bool) {
        if self.colony == 0 || dt_ms == 0 {
            return;
        }
        if fed == self.starving {
            self.starving = !fed;
            self.elapsed_ms = 0;
        }
        // Neither growth nor starvation can change a u32 more than 32 times.
        let period = if fed { DOUBLE_MS } else { HALVE_MS };
        let elapsed = u128::from(self.elapsed_ms) + u128::from(dt_ms);
        let count = (elapsed / u128::from(period)).min(32) as u32;
        self.elapsed_ms = (elapsed % u128::from(period)) as u64;
        if fed {
            self.colony = (u64::from(self.colony) << count).min(u64::from(self.cap)) as u32;
            if self.colony == self.cap {
                self.elapsed_ms = 0;
            }
        } else {
            self.colony = self.colony.checked_shr(count).unwrap_or(0);
            if self.colony == 0 {
                *self = Self::new(self.cap);
            }
        }
    }

    pub fn colony(&self) -> u32 {
        self.colony
    }

    /// The caller snapshots this when starting a batch.
    pub fn batch_yield(&self) -> u32 {
        self.colony / NEED
    }

    pub fn next_double_ms(&self) -> Option<u64> {
        (!self.starving && self.colony > 0 && self.colony < self.cap)
            .then(|| DOUBLE_MS - self.elapsed_ms)
    }

    pub fn next_halve_ms(&self) -> Option<u64> {
        self.starving.then(|| HALVE_MS - self.elapsed_ms)
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut w = Enc::new(b'V');
        w.int(self.cap);
        w.int(self.colony);
        w.byte(self.starving.into());
        w.word(self.elapsed_ms);
        w.finish()
    }

    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Dec::new(b, b'V')?;
        let vat = Self {
            cap: r.int()?,
            colony: r.int()?,
            starving: r.flag()?,
            elapsed_ms: r.word()?,
        };
        r.finish()?;
        let max_clock = if vat.starving { HALVE_MS } else { DOUBLE_MS };
        if vat.colony > vat.cap
            || vat.elapsed_ms >= max_clock
            || (vat.colony > 0 && vat.cap < START)
            || (vat.colony == 0 && (vat.starving || vat.elapsed_ms != 0))
            || (!vat.starving && vat.colony == vat.cap && vat.elapsed_ms != 0)
        {
            return Err(DecodeError::Invalid);
        }
        Ok(vat)
    }
}
