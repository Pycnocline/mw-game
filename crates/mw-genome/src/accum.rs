pub const ACC_UNIT: u64 = 100_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Accum {
    pub rem: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Payout {
    pub items: u32,
    /// Amount removed, in accumulator units.
    pub discarded: u64,
}

impl Accum {
    /// Split each contribution before multiplying by the count. Even at
    /// u32::MAX cycles the fractional part fits in u64. Counts above the
    /// public return type saturate, without corrupting the next cycle.
    pub fn add(&mut self, rate_milli: u32, percent: u32, times: u32) -> u32 {
        let per = u64::from(rate_milli) * u64::from(percent);
        let times = u64::from(times);
        let fractional = (per % ACC_UNIT) * times + u64::from(self.rem);
        self.rem = (fractional % ACC_UNIT) as u32;
        let whole = (per / ACC_UNIT)
            .saturating_mul(times)
            .saturating_add(fractional / ACC_UNIT);
        u32::try_from(whole).unwrap_or(u32::MAX)
    }

    pub fn peek(&self, rate_milli: u32, percent: u32, times: u32) -> u32 {
        let mut copy = *self;
        copy.add(rate_milli, percent, times)
    }

    /// Only a contribution strictly over the cap consumes the prior remainder.
    pub fn add_capped(&mut self, rate_milli: u32, percent: u32, cap_items: u32) -> Payout {
        let contribution = u64::from(rate_milli) * u64::from(percent);
        let cap = u64::from(cap_items) * ACC_UNIT;
        if contribution > cap {
            let discarded = contribution - cap + u64::from(self.rem);
            self.rem = 0;
            Payout {
                items: cap_items,
                discarded,
            }
        } else {
            Payout {
                items: self.add(rate_milli, percent, 1),
                discarded: 0,
            }
        }
    }
}
