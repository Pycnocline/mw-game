//! 聊天记录：每行带类型和时间，关着聊天框时只显示最近几条并渐隐。

use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 玩家说的话。
    Player,
    /// 命令的正常反馈。
    System,
    Error,
    /// 动作消息（/me）。
    Action,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub kind: Kind,
    pub text: String,
    /// 产生时的时刻，秒。
    pub born: f64,
}

pub struct ChatLog {
    lines: VecDeque<Line>,
    cap: usize,
}

impl Default for ChatLog {
    fn default() -> Self {
        Self::new(200)
    }
}

impl ChatLog {
    pub fn new(cap: usize) -> Self {
        Self {
            lines: VecDeque::new(),
            cap: cap.max(1),
        }
    }

    pub fn push(&mut self, kind: Kind, text: impl Into<String>, now: f64) {
        for part in text.into().lines() {
            if self.lines.len() == self.cap {
                self.lines.pop_front();
            }
            self.lines.push_back(Line {
                kind,
                text: part.to_string(),
                born: now,
            });
        }
    }

    pub fn clear(&mut self) {
        self.lines.clear();
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// 最近 `max` 条，旧的在前；`skip` 为向上滚过的条数（聊天框打开时才用）。
    pub fn recent(&self, max: usize, skip: usize) -> Vec<&Line> {
        let end = self.lines.len().saturating_sub(skip);
        let start = end.saturating_sub(max);
        self.lines.range(start..end).collect()
    }

    /// 聊天框关着时仍显示的行：`ttl` 秒内产生的，至多 `max` 条。
    pub fn fading(&self, now: f64, ttl: f64, max: usize) -> Vec<&Line> {
        let fresh: Vec<&Line> = self.lines.iter().filter(|l| now - l.born < ttl).collect();
        fresh[fresh.len().saturating_sub(max)..].to_vec()
    }
}
