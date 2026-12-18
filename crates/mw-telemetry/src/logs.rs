//! 有界日志环：保留最近若干条，可按级别、关键字和序号过滤。

use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl Level {
    pub fn name(self) -> &'static str {
        ["trace", "debug", "info", "warn", "error"][self as usize]
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.to_ascii_lowercase().as_str() {
            "trace" => Self::Trace,
            "debug" => Self::Debug,
            "info" => Self::Info,
            "warn" | "warning" => Self::Warn,
            "error" => Self::Error,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug)]
pub struct LogEntry {
    /// 单调递增序号，从 1 开始；客户端用它做增量拉取。
    pub seq: u64,
    pub t_ms: u64,
    pub level: Level,
    pub target: String,
    pub message: String,
}

pub struct LogRing {
    cap: usize,
    next: u64,
    items: VecDeque<LogEntry>,
}

impl LogRing {
    pub fn new(cap: usize) -> Self {
        Self {
            cap: cap.max(1),
            next: 1,
            items: VecDeque::new(),
        }
    }

    pub fn push(&mut self, t_ms: u64, level: Level, target: &str, message: &str) {
        if self.items.len() == self.cap {
            self.items.pop_front();
        }
        self.items.push_back(LogEntry {
            seq: self.next,
            t_ms,
            level,
            target: target.into(),
            message: message.into(),
        });
        self.next += 1;
    }

    /// 序号大于 `since` 且级别不低于 `min`、含关键字的最近 `limit` 条，旧到新。
    pub fn query(
        &self,
        since: u64,
        min: Level,
        contains: Option<&str>,
        limit: usize,
    ) -> Vec<LogEntry> {
        let mut hit: Vec<_> = self
            .items
            .iter()
            .rev()
            .filter(|e| e.seq > since && e.level >= min)
            .filter(|e| contains.is_none_or(|c| e.message.contains(c) || e.target.contains(c)))
            .take(limit)
            .cloned()
            .collect();
        hit.reverse();
        hit
    }

    pub fn dropped(&self) -> u64 {
        self.next - 1 - self.items.len() as u64
    }
}
