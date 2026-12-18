use crate::{Notification, Severity};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const MINUTE: u64 = 60_000;
const DAY: i64 = 1440;
const MAX_DIGEST: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuietHours {
    pub start_min: u16,
    pub end_min: u16,
    pub utc_offset_min: i32,
    pub bypass: Severity,
}
impl QuietHours {
    fn local(self, utc_ms: u64) -> u16 {
        ((utc_ms / MINUTE) as i64 + i64::from(self.utc_offset_min)).rem_euclid(DAY) as u16
    }

    /// 半开区间。相等或超出一天的端点关闭免打扰。
    pub fn is_quiet(&self, utc_ms: u64) -> bool {
        let m = self.local(utc_ms);
        let (start, end) = (self.start_min, self.end_min);
        if i64::from(start.max(end)) >= DAY {
            return false;
        }
        if start > end {
            m >= start || m < end
        } else {
            (start..end).contains(&m)
        }
    }

    /// 返回之后第一个结束边界的 UTC 时间，丢弃输入的分钟内偏移。
    pub fn next_end_ms(&self, utc_ms: u64) -> u64 {
        let delta =
            (i64::from(self.end_min) - i64::from(self.local(utc_ms)) - 1).rem_euclid(DAY) + 1;
        (utc_ms - utc_ms % MINUTE).saturating_add(delta as u64 * MINUTE)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Digest {
    pub items: Vec<Notification>,
    pub dropped: u32,
}
impl Digest {
    fn insert(&mut self, n: Notification) {
        let i = self.items.partition_point(|item| item.at_ms <= n.at_ms);
        self.items.insert(i, n);
        if self.items.len() > MAX_DIGEST {
            self.items.pop();
            self.dropped = self.dropped.saturating_add(1);
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gate {
    q: QuietHours,
    digests: BTreeMap<u64, Digest>,
}
impl Gate {
    pub fn new(q: QuietHours) -> Self {
        Self {
            q,
            digests: BTreeMap::new(),
        }
    }
    pub fn push(&mut self, n: Notification) -> Option<Notification> {
        if n.severity >= self.q.bypass || !self.q.is_quiet(n.at_ms) {
            return Some(n);
        }
        self.digests
            .entry(self.q.next_end_ms(n.at_ms))
            .or_default()
            .insert(n);
        None
    }
    /// 延迟调用时按结束时间依次取走各天汇总，直到返回 None。
    pub fn on_time(&mut self, now_ms: u64) -> Option<Digest> {
        let (&first, _) = self.digests.first_key_value()?;
        if first > now_ms {
            return None;
        }
        self.digests.remove(&first)
    }
    pub(crate) fn valid(&self) -> bool {
        self.digests.iter().all(|(&end, d)| {
            (1..=MAX_DIGEST).contains(&d.items.len())
                && d.items.is_sorted_by_key(|n| n.at_ms)
                && d.items.iter().all(|n| {
                    self.q.is_quiet(n.at_ms)
                        && n.severity < self.q.bypass
                        && self.q.next_end_ms(n.at_ms) == end
                })
        })
    }
}
