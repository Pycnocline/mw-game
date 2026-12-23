//! 代理增量事件缓冲：记录聊天、提示、操作结果、死亡与存档提示。

use serde_json::{json, Value};
use std::collections::VecDeque;

/// 缓冲最多保留的事件条数。
const MAX_EVENTS: usize = 512;

/// 一条可增量读取的事件记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    /// 单调递增序号，从 1 开始。
    pub seq: u64,
    /// 事件发生时的游戏毫秒。
    pub t_ms: u64,
    /// 事件类型标识（如 `notice`、`chat`、`action`、`death`、`save`）。
    pub kind: String,
    /// 可读文本。
    pub text: String,
}

impl Event {
    /// 转为约定 JSON 对象。
    pub fn to_json(&self) -> Value {
        json!({
            "seq": self.seq,
            "t_ms": self.t_ms,
            "kind": self.kind,
            "text": self.text,
        })
    }
}

/// 有界事件缓冲。
#[derive(Default)]
pub struct EventLog {
    next_seq: u64,
    dropped: u64,
    items: VecDeque<Event>,
}

impl EventLog {
    /// 创建空事件缓冲。
    pub fn new() -> Self {
        Self::default()
    }

    /// 追加一条事件并分配序号。
    pub fn push(&mut self, t_ms: u64, kind: impl Into<String>, text: impl Into<String>) {
        self.next_seq += 1;
        if self.items.len() >= MAX_EVENTS {
            self.items.pop_front();
            self.dropped += 1;
        }
        self.items.push_back(Event {
            seq: self.next_seq,
            t_ms,
            kind: kind.into(),
            text: text.into(),
        });
    }

    /// 返回 `seq > since` 的事件切片副本。
    pub fn since(&self, since: u64) -> Vec<Event> {
        self.items
            .iter()
            .filter(|e| e.seq > since)
            .cloned()
            .collect()
    }

    /// 最近一次分配的事件序号。
    pub fn last_seq(&self) -> u64 {
        self.next_seq
    }

    /// 因缓冲已满丢弃的旧事件数。
    pub fn dropped(&self) -> u64 {
        self.dropped
    }
}
