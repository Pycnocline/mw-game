use crate::{codec, DecodeError};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub max_settle_ms: u64,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            max_settle_ms: 604_800_000,
        }
    }
}

impl Policy {
    /// The caller applies the dormant transition once the target is reached.
    pub fn settle_target(&self, last_active_ms: u64, now_ms: u64) -> (u64, bool) {
        let limit = last_active_ms.saturating_add(self.max_settle_ms);
        (now_ms.min(limit), now_ms > limit)
    }

    pub fn encode(&self) -> Vec<u8> {
        codec::encode(b'D', self)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        codec::decode(b'D', bytes)
    }
}

/// At most one pending wakeup per base. Both indexes are updated together.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scheduler {
    by_base: BTreeMap<u32, u64>,
    due: BTreeSet<(u64, u32)>,
}

impl Scheduler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn schedule(&mut self, base: u32, at_ms: u64) {
        self.cancel(base);
        self.by_base.insert(base, at_ms);
        self.due.insert((at_ms, base));
    }

    pub fn cancel(&mut self, base: u32) {
        if let Some(at) = self.by_base.remove(&base) {
            self.due.remove(&(at, base));
        }
    }

    /// 最早的预约时刻，没有预约时为空。
    pub fn next_due(&self) -> Option<u64> {
        self.due.first().map(|&(at, _)| at)
    }

    pub fn pop_due(&mut self, now_ms: u64) -> Vec<(u32, u64)> {
        let mut ready = Vec::new();
        while let Some(&(at, base)) = self.due.first() {
            if at > now_ms {
                break;
            }
            self.cancel(base);
            ready.push((base, at));
        }
        ready
    }

    pub fn encode(&self) -> Vec<u8> {
        codec::encode(b'S', &self.due)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut s = Self::new();
        let pairs: Vec<(u64, u32)> = codec::decode(b'S', bytes)?;
        for (at, base) in pairs {
            if s.by_base.contains_key(&base) || s.due.last().is_some_and(|&prev| prev >= (at, base))
            {
                return Err(DecodeError::Invalid);
            }
            s.schedule(base, at);
        }
        Ok(s)
    }
}
