pub fn fit_percent(target: u8, actual: u8) -> Option<u32> {
    match target.abs_diff(actual) {
        0 => Some(100),
        1 => Some(75),
        2 => Some(50),
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Colony {
    pub amount: u32,
    pub(crate) at: u64,
    pub(crate) supplied: bool,
    pub(crate) elapsed: u64,
}
impl Colony {
    pub fn inoculated(now_ms: u64) -> Self {
        Self {
            amount: 10,
            at: now_ms,
            supplied: true,
            elapsed: 0,
        }
    }
    pub(crate) fn period(&self) -> u64 {
        if self.supplied {
            30000
        } else {
            60000
        }
    }
    pub(crate) fn change_after(&self, cap: u32) -> Option<u64> {
        if self.amount == 0 || (self.supplied && self.amount >= cap) {
            None
        } else {
            Some(self.period() - self.elapsed)
        }
    }
    pub fn advance_to(&mut self, now_ms: u64, supplied: bool, cap: u32) {
        if now_ms < self.at {
            return;
        }
        if supplied != self.supplied {
            self.elapsed = 0;
            self.supplied = supplied;
        }
        let delta = now_ms - self.at;
        self.at = now_ms;
        let period = self.period();
        let carry = self.elapsed + delta % period;
        let steps = delta / period + carry / period;
        self.elapsed = carry % period;
        if self.amount == 0 {
            return;
        }
        if supplied {
            let grown = u64::from(self.amount) << (steps.min(32) as u32);
            self.amount = grown.min(u64::from(cap)) as u32;
        } else {
            self.amount = self.amount.checked_shr(steps.min(32) as u32).unwrap_or(0);
        }
    }
}
