//! 令牌按六万分之一枚累计，避免每次重试丢掉小数部分。窗口从游戏时刻零对齐。
use crate::{codec, DecodeError};
use serde::{Deserialize, Serialize};

const ONE: u64 = 60000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateLimited {
    pub retry_after_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limiter {
    per_minute: u32,
    burst: u32,
    available: u64,
    updated_ms: u64,
}

impl Limiter {
    pub fn new(per_minute: u32, burst: u32) -> Self {
        Self {
            per_minute,
            burst,
            available: u64::from(burst) * ONE,
            updated_ms: 0,
        }
    }
    pub fn try_take(&mut self, now_ms: u64) -> Result<(), RateLimited> {
        let delta = now_ms.saturating_sub(self.updated_ms);
        self.updated_ms = self.updated_ms.max(now_ms);
        let rate = u64::from(self.per_minute);
        self.available = self
            .available
            .saturating_add(delta.saturating_mul(rate))
            .min(u64::from(self.burst) * ONE);
        if self.available < ONE {
            let retry_after_ms = if self.burst == 0 || rate == 0 {
                u64::MAX
            } else {
                (ONE - self.available)
                    .div_ceil(rate)
                    .saturating_add(self.updated_ms - now_ms)
            };
            return Err(RateLimited { retry_after_ms });
        }
        self.available -= ONE;
        Ok(())
    }

    pub fn encode(&self) -> Vec<u8> {
        codec::encode(3, self)
    }
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        let l: Self = codec::decode(3, b)?;
        if l.available > u64::from(l.burst) * ONE {
            return Err(DecodeError);
        }
        Ok(l)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BudgetExhausted;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    limit: u32,
    window_ms: u64,
    used: u32,
    index: u64,
}

impl Budget {
    pub fn new(limit: u32, window_ms: u64) -> Self {
        Self {
            limit,
            window_ms,
            used: 0,
            index: 0,
        }
    }
    pub fn try_take(&mut self, now_ms: u64) -> Result<(), BudgetExhausted> {
        let index = now_ms.checked_div(self.window_ms).ok_or(BudgetExhausted)?;
        if index < self.index {
            return Err(BudgetExhausted);
        }
        if index > self.index {
            self.index = index;
            self.used = 0;
        }
        if self.used == self.limit {
            return Err(BudgetExhausted);
        }
        self.used += 1;
        Ok(())
    }
    pub fn encode(&self) -> Vec<u8> {
        codec::encode(4, self)
    }
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        let budget: Self = codec::decode(4, b)?;
        if budget.used > budget.limit || budget.index.checked_mul(budget.window_ms).is_none() {
            return Err(DecodeError);
        }
        Ok(budget)
    }
}
