use crate::{format::MARKER, format_event, BridgeEvent};
use serde::{Deserialize, Serialize};

const CAPACITY: u64 = 20;
const PERIOD_MS: u64 = 3_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outbox {
    tokens: u64,
    refill_ms: u64,
    queue: Vec<BridgeEvent>,
    merged: u64,
}

impl Default for Outbox {
    fn default() -> Self {
        Self {
            tokens: CAPACITY,
            refill_ms: 0,
            queue: Vec::new(),
            merged: 0,
        }
    }
}

impl Outbox {
    pub fn new() -> Self {
        Self::default()
    }

    /// 一个轮询批次最多保留桶容量条原文。超额事件只保存数量。
    pub fn push(&mut self, e: BridgeEvent) {
        if self.merged > 0 || self.queue.len() >= CAPACITY as usize {
            self.merged = self.merged.saturating_add(1);
        } else {
            self.queue.push(e);
        }
    }

    fn refill(&mut self, now_ms: u64) {
        let periods = now_ms.saturating_sub(self.refill_ms) / PERIOD_MS;
        self.tokens = (self.tokens + periods).min(CAPACITY);
        if self.tokens == CAPACITY {
            // 满桶不积攒额外额度。
            self.refill_ms = now_ms.max(self.refill_ms);
        } else {
            self.refill_ms += periods * PERIOD_MS;
        }
    }

    /// 消息时间用于显示；桶只按调用方的轮询时间补充。每条汇总同样占一枚令牌。
    pub fn poll(&mut self, now_ms: u64, utc_offset_min: i32) -> Vec<String> {
        self.refill(now_ms);
        let mut result = Vec::new();
        for e in self.queue.drain(..) {
            if self.tokens > 0 {
                self.tokens -= 1;
                result.push(format_event(&e, utc_offset_min));
            } else {
                self.merged = self.merged.saturating_add(1);
            }
        }
        // 带积压时 push 仅增加计数，原文队列为空，所以下一枚令牌先用于旧汇总。
        if self.merged > 0 && self.tokens > 0 {
            self.tokens -= 1;
            result.push(format!("{MARKER} 另有 {} 条事件已合并", self.merged));
            self.merged = 0;
        }
        result
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = vec![1];
        serde_json::to_writer(&mut bytes, self).expect("基本类型可以编码");
        bytes.extend(checksum(&bytes));
        bytes
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let (payload, check) = bytes.split_at(bytes.len().saturating_sub(8));
        let data = payload.strip_prefix(&[1]).ok_or(DecodeError::Version)?;
        if checksum(payload) != check {
            return Err(DecodeError::Corrupt);
        }
        let v: Self = serde_json::from_slice(data).map_err(|_| DecodeError::Invalid)?;
        if v.tokens > CAPACITY
            || v.queue.len() > CAPACITY as usize
            || (v.merged > 0 && !v.queue.is_empty() && v.queue.len() != CAPACITY as usize)
        {
            return Err(DecodeError::Invalid);
        }
        Ok(v)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    Version,
    Corrupt,
    Invalid,
}

// 存储损坏检测，不承担身份验证。
fn checksum(bytes: &[u8]) -> [u8; 8] {
    bytes
        .iter()
        .fold(0xcbf2_9ce4_8422_2325u64, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
        })
        .to_le_bytes()
}
