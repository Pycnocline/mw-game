//! One-second buckets with coalesced sub-second spans at each boundary.
//! Bucket totals alone cannot evict the correct power at a fractional second.
use crate::{
    bounded,
    codec::{Dec, DecodeError, Enc},
    Mu, Units,
};
use std::collections::VecDeque;
const HOUR: u64 = 3_600_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    S10,
    M1,
    M10,
    H1,
}
impl Window {
    fn ms(self) -> u64 {
        match self {
            Self::S10 => 10_000,
            Self::M1 => 60_000,
            Self::M10 => 600_000,
            Self::H1 => HOUR,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Bucket {
    spans: VecDeque<(u64, Units)>,
    ms: u64,
    sum: u128,
}

impl Bucket {
    fn add(&mut self, n: u64, p: Units) {
        if let Some((length, _)) = self.spans.back_mut().filter(|x| x.1 == p) {
            *length += n;
        } else {
            self.spans.push_back((n, p));
        }
        self.ms += n;
        self.sum += u128::from(n) * u128::from(p);
    }
    fn drop_first(&mut self, mut n: u64) {
        self.ms -= n;
        while n > 0 {
            let (len, p) = self.spans.front_mut().unwrap();
            let drop = n.min(*len);
            self.sum -= u128::from(drop) * u128::from(*p);
            *len -= drop;
            n -= drop;
            if *len == 0 {
                self.spans.pop_front();
            }
        }
    }
    fn tail(&self, mut n: u64) -> u128 {
        if n >= self.ms {
            return self.sum;
        }
        let mut total = 0;
        for &(ms, p) in self.spans.iter().rev() {
            let take = n.min(ms);
            total += u128::from(take) * u128::from(p);
            n -= take;
            if n == 0 {
                break;
            }
        }
        total
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stat {
    buckets: VecDeque<Bucket>,
    /// Retained interval length, capped at an hour.
    retained: u64,
    /// Position of the next tick within a game second.
    phase: u64,
}

impl Stat {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn record(&mut self, dt_ms: u64, power: Units) {
        let mut dt = dt_ms.min(HOUR);
        if dt_ms >= HOUR {
            self.phase = (self.phase + dt_ms % 1000) % 1000;
            self.buckets.clear();
            self.retained = 0;
        }
        let mut trim = (self.retained + dt).saturating_sub(HOUR);
        self.retained += dt - trim;
        while trim > 0 {
            let bucket = self.buckets.front_mut().unwrap();
            if bucket.ms <= trim {
                trim -= bucket.ms;
                self.buckets.pop_front();
            } else {
                bucket.drop_first(trim);
                trim = 0;
            }
        }
        while dt > 0 {
            let n = (1000 - self.phase).min(dt);
            if self.phase == 0 || self.buckets.is_empty() {
                self.buckets.push_back(Bucket::default())
            }
            self.buckets.back_mut().unwrap().add(n, power);
            self.phase = (self.phase + n) % 1000;
            dt -= n;
        }
    }
    fn sum(&self, w: Window) -> u128 {
        let mut left = w.ms().min(self.retained);
        let mut total = 0;
        for bucket in self.buckets.iter().rev() {
            total += bucket.tail(left);
            left = left.saturating_sub(bucket.ms);
            if left == 0 {
                break;
            }
        }
        total
    }
    pub fn total_units(&self, w: Window) -> u64 {
        bounded(self.sum(w) / 1000)
    }
    pub fn total_mu(&self, w: Window) -> Mu {
        bounded(self.sum(w))
    }
    pub fn average_milli(&self, w: Window) -> u64 {
        let dt = w.ms().min(self.retained);
        if dt == 0 {
            return 0;
        }
        bounded(self.sum(w) * 1000 / u128::from(dt))
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new(6);
        e.word(self.retained);
        e.word(self.phase);
        e.word(self.buckets.len() as u64);
        for b in &self.buckets {
            e.word(b.spans.len() as u64);
            for &(ms, power) in &b.spans {
                e.word(ms);
                e.word(power)
            }
        }
        e.finish()
    }
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        let mut d = Dec::new(b, 6)?;
        let retained = d.word()?;
        let phase = d.word()?;
        let count = d.word()?;
        if retained > HOUR
            || phase >= 1000
            || count > 3601
            || retained < HOUR && phase != retained % 1000
        {
            return Err(DecodeError::Invalid);
        }
        let mut buckets = VecDeque::new();
        let mut remaining = retained;
        let mut offset = if retained == HOUR { phase } else { 0 };
        for _ in 0..count {
            if remaining == 0 {
                return Err(DecodeError::Invalid);
            }
            let target = remaining.min(1000 - offset);
            let mut bucket = Bucket::default();
            let parts = d.word()?;
            if parts > target {
                return Err(DecodeError::Invalid);
            }
            for _ in 0..parts {
                let ms = d.word()?;
                let power = d.word()?;
                if ms == 0
                    || ms > target - bucket.ms
                    || bucket.spans.back().is_some_and(|s| s.1 == power)
                {
                    return Err(DecodeError::Invalid);
                }
                bucket.add(ms, power);
            }
            if bucket.ms != target {
                return Err(DecodeError::Invalid);
            }
            remaining -= target;
            buckets.push_back(bucket);
            offset = 0;
        }
        if remaining != 0 {
            return Err(DecodeError::Invalid);
        }
        d.finish()?;
        Ok(Self {
            retained,
            phase,
            buckets,
        })
    }
}
