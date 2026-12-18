use crate::{coin_reward, DataError};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goal {
    Obtain(String),
    Place(String),
    Deliver { item: String, qty: u32 },
    Reach(String),
    Form(String),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Obtained(String),
    Placed(String),
    Delivered { item: String, qty: u32 },
    Reached(String),
    Formed(String),
    OrderCancelled,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reward {
    Coins(u32),
    Items(Vec<(String, u32)>),
    Bag(u8),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quest {
    pub id: String,
    pub chapter: String,
    pub goal: Goal,
    pub star: bool,
    pub reward: Reward,
    pub optional: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaimError {
    NotDone,
    AlreadyClaimed,
}

impl Goal {
    fn observation(&self, ev: &Event) -> Option<(u32, u32)> {
        match (self, ev) {
            (Self::Obtain(a), Event::Obtained(b))
            | (Self::Place(a), Event::Placed(b))
            | (Self::Reach(a), Event::Reached(b))
            | (Self::Form(a), Event::Formed(b))
                if a == b =>
            {
                Some((1, 1))
            }
            (Self::Deliver { item, qty }, Event::Delivered { item: k, qty: n })
                if item == k && *qty > 0 && *n > 0 =>
            {
                Some((*n, *qty))
            }
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Book {
    done: BTreeMap<String, u64>,
    progress: BTreeMap<String, u32>,
    claimed: BTreeSet<String>,
    seen_events: BTreeSet<u64>,
}

impl Book {
    pub fn apply(
        &mut self,
        quests: &[Quest],
        event_id: u64,
        player: u64,
        ev: &Event,
    ) -> Vec<String> {
        let mut completed = Vec::new();
        if !self.seen_events.insert(event_id) {
            return completed;
        }
        for q in quests {
            if self.done.contains_key(&q.id) {
                continue;
            }
            let Some((add, target)) = q.goal.observation(ev) else {
                continue;
            };
            let current = self.progress.entry(q.id.clone()).or_default();
            *current = current.saturating_add(add).min(target);
            if *current == target {
                self.done.insert(q.id.clone(), player);
                completed.push(q.id.clone());
            }
        }
        completed
    }
    pub fn apply_all(&mut self, quests: &[Quest], events: &[(u64, u64, Event)]) -> Vec<String> {
        events
            .iter()
            .flat_map(|(id, player, ev)| self.apply(quests, *id, *player, ev))
            .collect()
    }
    pub fn progress(&self, id: &str) -> u32 {
        self.progress.get(id).copied().unwrap_or_default()
    }
    pub fn team_done(&self, id: &str) -> Option<u64> {
        self.done.get(id).copied()
    }
    pub fn claim(&mut self, quests: &[Quest], id: &str) -> Result<Reward, ClaimError> {
        let q = quests
            .iter()
            .find(|q| q.id == id)
            .ok_or(ClaimError::NotDone)?;
        if self.team_done(id).is_none() {
            return Err(ClaimError::NotDone);
        }
        if !self.claimed.insert(id.to_owned()) {
            return Err(ClaimError::AlreadyClaimed);
        }
        Ok(match &q.reward {
            Reward::Coins(_) => Reward::Coins(coin_reward(q.star)),
            other => other.clone(),
        })
    }
    pub(crate) fn valid(&self) -> bool {
        self.claimed.iter().all(|id| self.done.contains_key(id))
            && self.done.keys().all(|id| self.progress(id) > 0)
    }
}

/// required_firsts 由配方可达性检查提供，包含禁止奖励的首件及直接原料。
pub fn check_rewards(quests: &[Quest], required_firsts: &BTreeSet<String>) -> Vec<DataError> {
    let mut errors = Vec::new();
    let mut ids = BTreeSet::new();
    for q in quests {
        let mut fail = |s: &str| errors.push(DataError(format!("任务 {}，{s}", q.id)));
        if q.id.trim().is_empty() || !ids.insert(&q.id) {
            fail("重复或空标识");
        }
        match &q.reward {
            Reward::Items(items) => {
                if items.is_empty() {
                    fail("缺少奖励");
                }
                for (key, count) in items {
                    if required_firsts.contains(key) {
                        fail(&format!("主线必需物品 {key}"));
                    }
                    if key.trim().is_empty() || *count == 0 {
                        fail("无效奖励物品");
                    }
                }
            }
            Reward::Bag(tier) if !(1..=4).contains(tier) => fail("无效奖励袋等级"),
            Reward::Coins(n) if *n != coin_reward(q.star) => fail("任务工分与星标不符"),
            _ => {}
        }
    }
    errors
}

pub fn check_chapters(quests: &[Quest], main: &[&str]) -> Vec<DataError> {
    let mut errors = Vec::new();
    for &chapter in main {
        let count = quests.iter().filter(|q| q.chapter == chapter).count();
        if !(10..=25).contains(&count) {
            errors.push(DataError(format!(
                "主线章节 {chapter} 有 {count} 个任务，应为 10 至 25 个"
            )));
        }
    }
    errors
}
