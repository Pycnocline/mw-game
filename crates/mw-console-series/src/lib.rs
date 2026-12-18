//! Rolling, sparse integer statistics. Input timestamps come from the shared game clock.
#![forbid(unsafe_code)]
mod codec;
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Resolution {
    Minute,
    Hour,
    Day,
}
pub const KEEP: [usize; 3] = [1440, 720, 365];
const WIDTH: [u64; 3] = [60_000, 3_600_000, 86_400_000];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bucket {
    pub start_ms: u64,
    pub count: u32,
    pub sum: i64,
    pub min: i64,
    pub max: i64,
    pub last: i64,
}
impl Bucket {
    fn record(&mut self, value: i64) {
        self.count = self.count.saturating_add(1);
        self.sum = self.sum.saturating_add(value);
        self.min = self.min.min(value);
        self.max = self.max.max(value);
        self.last = value;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SeriesError {
    TimeWentBack,
    Corrupt,
    Version,
}

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Series {
    last_ms: Option<u64>,
    levels: [VecDeque<Bucket>; 3],
}
impl Series {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn record(&mut self, at_ms: u64, value: i64) -> Result<(), SeriesError> {
        if self.last_ms.is_some_and(|t| t > at_ms) {
            return Err(SeriesError::TimeWentBack);
        }
        self.last_ms = Some(at_ms);
        for (i, level) in self.levels.iter_mut().enumerate() {
            let start_ms = at_ms / WIDTH[i] * WIDTH[i];
            if let Some(last) = level.back_mut() {
                if last.start_ms == start_ms {
                    last.record(value);
                    continue;
                }
            }
            if level.len() == KEEP[i] {
                level.pop_front();
            }
            level.push_back(Bucket {
                start_ms,
                count: 1,
                sum: value,
                min: value,
                max: value,
                last: value,
            });
        }
        Ok(())
    }
    pub fn query(&self, res: Resolution, from_ms: u64, to_ms: u64) -> Vec<Bucket> {
        if to_ms <= from_ms {
            return Vec::new();
        }
        let data = &self.levels[res as usize];
        let start = data.partition_point(|b| b.start_ms < from_ms);
        let end = data.partition_point(|b| b.start_ms < to_ms);
        data.range(start..end).copied().collect()
    }
    pub fn latest(&self, res: Resolution) -> Option<Bucket> {
        self.levels[res as usize].back().copied()
    }
}
