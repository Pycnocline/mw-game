use super::*;
use crate::bounded;

impl Array {
    /// While there is energy in the pool, withdrawals have priority over
    /// self-discharge. Empty pools pass current input through without counting
    /// it as both a deposit and a withdrawal. A broken assembly is frozen.
    pub fn advance(&mut self, mut dt_ms: u64, input: Units, output: Units) -> ArrayStep {
        let mut step = ArrayStep::default();
        if self.broken {
            return step;
        }
        let (cap, leak, power) = (self.capacity_mu(), self.leak(), self.power());
        let (i, o) = (input.min(power), output.min(power));
        let pass = i.min(o);
        let (need, surplus) = (o - pass, i - pass);
        while dt_ms > 0 {
            if self.stored == 0 {
                if surplus == 0 || cap == 0 {
                    step.passed_through_mu = pass.saturating_mul(dt_ms);
                    break;
                }
                self.stored = surplus.min(cap);
                step.passed_through_mu = pass;
                step.charged_mu = self.stored;
                dt_ms -= 1;
            } else if self.stored < need + leak {
                // Final fractional step, or a steady trickle smaller than
                // the nominal leak. Newly deposited energy cannot leak yet.
                let taken = need.min(self.stored);
                let loss = self.stored - taken;
                let next = surplus.min(cap);
                let ms = if next == self.stored { dt_ms } else { 1 };
                step.record(ms, pass + next, pass + taken, loss);
                self.stored = next;
                dt_ms -= ms;
            } else if surplus >= leak {
                let gain =
                    bounded(u128::from(surplus - leak) * u128::from(dt_ms)).min(cap - self.stored);
                // At full capacity only replacement of withdrawals and
                // actual self-discharge can still be accepted.
                step.record(dt_ms, o + leak, o, leak);
                step.charged_mu = step.charged_mu.saturating_add(gain);
                self.stored += gain;
                break;
            } else {
                let drain = need + leak - surplus;
                let ms = (1 + (self.stored - (need + leak)) / drain).min(dt_ms);
                step.record(ms, i, o, leak);
                self.stored -= drain * ms;
                dt_ms -= ms;
            }
        }
        step
    }

    pub fn view(&self, input: Units, output: Units) -> ArrayView {
        let (cap, leak, power) = (self.capacity_mu(), self.leak(), self.power());
        let (i, o) = (input.min(power), output.min(power));
        let mut next = self.clone();
        next.advance(1, input, output);
        let net_per_s = (i128::from(next.stored) - i128::from(self.stored)) as i64;
        let time_to_full_or_empty_ms = if self.broken || cap == 0 {
            None
        } else if self.stored > 0 && i <= o {
            Some(self.stored.div_ceil(o - i + leak))
        } else if next.stored == cap && self.stored != cap {
            Some(1)
        } else if self.stored < cap && i > o + leak {
            Some(1 + (cap - next.stored).div_ceil(i - o - leak))
        } else {
            None
        };
        ArrayView {
            capacity_mu: cap,
            stored_mu: self.stored,
            max_charge: power,
            max_discharge: power,
            leak_per_hour: leak * 3600,
            hold_ms_full: (leak > 0).then(|| cap.div_ceil(leak)),
            net_per_s,
            time_to_full_or_empty_ms,
        }
    }
}
impl ArrayStep {
    fn record(&mut self, ms: u64, charge: u64, draw: u64, leak: u64) {
        self.charged_mu = self.charged_mu.saturating_add(charge.saturating_mul(ms));
        self.discharged_mu = self.discharged_mu.saturating_add(draw.saturating_mul(ms));
        self.leaked_mu = self.leaked_mu.saturating_add(leak.saturating_mul(ms));
    }
}
