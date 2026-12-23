//! 代理事件环形缓冲：记录聊天、提示、动作结果、死亡与存档提示。

use serde_json::{json, Value};
use std::collections::VecDeque;

/// 事件日志容量上限（环形保留最新条数）。
const MAX_EVENTS: usize = 512;

/// 代理事件条目，供 `agent.events` 增量读取。
#[derive(Clone, Debug)]
pub struct AgentEvent {
    /// 单调递增序号。
    pub seq: u64,
    /// 事件记录时的游戏毫秒（标题界面为 0）。
    pub t_ms: u64,
    /// 事件类别：`chat`、`notice`、`action`、`death`、`save`。
    pub kind: String,
    /// 事件文本。
    pub text: String,
}

impl AgentEvent {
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

/// 代理事件环形缓冲。
#[derive(Default)]
pub struct EventLog {
    next_seq: u64,
    last_chat_len: usize,
    items: VecDeque<AgentEvent>,
}

impl EventLog {
    /// 记一条事件。
    pub fn push(&mut self, t_ms: u64, kind: &str, text: impl Into<String>) {
        let seq = self.next_seq;
        self.next_seq += 1;
        if self.items.len() >= MAX_EVENTS {
            self.items.pop_front();
        }
        self.items.push_back(AgentEvent {
            seq,
            t_ms,
            kind: kind.to_string(),
            text: text.into(),
        });
    }

    /// 下一条事件的序号，用于动作前标记起点。
    pub fn next_seq(&self) -> u64 {
        self.next_seq
    }

    /// 读取 `seq >= since` 的增量事件。
    pub fn since(&self, since: u64) -> Vec<Value> {
        self.items
            .iter()
            .filter(|e| e.seq >= since)
            .map(AgentEvent::to_json)
            .collect()
    }

    /// 同步聊天记录增量，防止重复记录。
    pub fn sync_chat(&mut self, t_ms: u64, lines: &[&mw_chat::Line]) {
        if lines.len() < self.last_chat_len {
            self.last_chat_len = 0;
        }
        for line in &lines[self.last_chat_len..] {
            self.push(t_ms, "chat", line.text.clone());
        }
        self.last_chat_len = lines.len();
    }
}
