//! 团队需求板。只统计游戏内需求箱传入的存入事件，团队授权与真实交货由调用方负责。
//! 状态变更按游戏时间推进；留言允许迟到，显示时按原时间与序号排序。
#![forbid(unsafe_code)]

mod actions;
mod codec;
mod time;

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const CLAIM_TIMEOUT_MS: u64 = 172800000;
pub const AUTO_CLOSE_MS: u64 = 86400000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReqState {
    Open,
    Claimed,
    Delivered,
    Closed,
    Cancelled,
    Expired,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub id: u64,
    pub team: u32,
    pub author: u64,
    pub item: String,
    pub qty: u32,
    pub note: String,
    pub due_ms: Option<u64>,
    pub state: ReqState,
    pub claimed_by: Option<u64>,
    pub claimed_ms: u64,
    pub last_progress_ms: u64,
    pub filled: u64,
    pub delivered_ms: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BoardEvent {
    Posted { id: u64 },
    Claimed { id: u64, by: u64 },
    Unclaimed { id: u64 },
    ClaimTimeout { id: u64 },
    Filled { id: u64, total: u64 },
    Delivered { id: u64 },
    Closed { id: u64, auto: bool },
    Cancelled { id: u64 },
    Expired { id: u64 },
    Message { id: u64, seq: u32 },
}

impl BoardEvent {
    pub fn id(&self) -> u64 {
        use BoardEvent::*;
        match *self {
            Posted { id }
            | Claimed { id, .. }
            | Unclaimed { id }
            | ClaimTimeout { id }
            | Filled { id, .. }
            | Delivered { id }
            | Closed { id, .. }
            | Cancelled { id }
            | Expired { id }
            | Message { id, .. } => id,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Message {
    pub seq: u32,
    pub at_ms: u64,
    pub author: u64,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoardError {
    NoSuchRequest,
    NotOpen,
    AlreadyClaimed,
    NotClaimer,
    Finished,
    NotAuthor,
    BadArgument,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Handoff {
    pub at_ms: u64,
    pub event: BoardEvent,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Board {
    requests: BTreeMap<u64, Request>,
    messages: BTreeMap<u64, Vec<Message>>,
    history: Vec<Handoff>,
    drained: usize,
    // 每个未结束的需求至多有一个待处理时刻，按时刻、需求编号排序。
    timers: BTreeSet<(u64, u64)>,
    clock: u64,
}

impl Board {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn get(&self, id: u64) -> Option<&Request> {
        self.requests.get(&id)
    }
    pub fn list(&self, team: u32) -> Vec<&Request> {
        self.requests.values().filter(|r| r.team == team).collect()
    }
    pub fn thread(&self, id: u64) -> Vec<&Message> {
        let mut messages: Vec<_> = self.messages.get(&id).into_iter().flatten().collect();
        messages.sort_by_key(|m| (m.at_ms, m.seq));
        messages
    }
    pub fn history(&self, id: u64) -> impl Iterator<Item = &Handoff> {
        self.history
            .iter()
            .filter(move |change| change.event.id() == id)
    }
    pub fn drain_events(&mut self) -> Vec<BoardEvent> {
        let events = self.history[self.drained..]
            .iter()
            .map(|h| h.event)
            .collect();
        self.drained = self.history.len();
        events
    }
    fn emit(&mut self, at_ms: u64, event: BoardEvent) {
        self.history.push(Handoff { at_ms, event });
    }
}
