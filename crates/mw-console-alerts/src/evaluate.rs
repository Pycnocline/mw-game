use crate::{save::pairs, Alert, AlertKind, Key, Severity};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cmp {
    Ge,
    Le,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    pub id: u32,
    pub kind: u16,
    pub cmp: Cmp,
    pub threshold: i64,
    pub hold_ms: u64,
    pub clear_ms: u64,
    pub severity: Severity,
}
impl Rule {
    fn matches(self, value: i64) -> bool {
        match self.cmp {
            Cmp::Ge => value >= self.threshold,
            Cmp::Le => value <= self.threshold,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedError {
    TimeWentBack,
    UnknownRule,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Track {
    through: u64,
    value: i64,
    fired: bool,
    // 当前样本在阈值哪一侧就从那段的起点算。侧内的数值变化不重置计时。
    since: u64,
}
impl Track {
    fn advance(&mut self, key: Key, rule: Rule, until: u64, events: &mut Vec<Alert>) {
        self.through = self.through.max(until);
        if self.fired == rule.matches(self.value) {
            return;
        }
        let (kind, wait) = if self.fired {
            (AlertKind::Resolved, rule.clear_ms)
        } else {
            (AlertKind::Fired, rule.hold_ms)
        };
        if let Some(at_ms) = self.since.checked_add(wait).filter(|&time| time <= until) {
            self.fired = !self.fired;
            events.push(Alert {
                key,
                kind,
                at_ms,
                value: self.value,
                severity: rule.severity,
            });
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evaluator {
    rules: BTreeMap<u32, Rule>,
    #[serde(with = "pairs")]
    tracks: BTreeMap<Key, Track>,
    pending: Vec<Alert>,
}
impl Evaluator {
    pub fn new(rules: Vec<Rule>) -> Self {
        Self {
            rules: rules.into_iter().map(|r| (r.id, r)).collect(),
            tracks: BTreeMap::new(),
            pending: Vec::new(),
        }
    }

    /// 各键独立推进。已由 poll 确认过的时间段不能再补写更早的样本。
    pub fn feed(
        &mut self,
        base: u32,
        subject: u64,
        rule: u32,
        at_ms: u64,
        value: i64,
    ) -> Result<(), FeedError> {
        let key = Key {
            base,
            subject,
            rule,
        };
        let r = *self.rules.get(&rule).ok_or(FeedError::UnknownRule)?;
        let track = self.tracks.entry(key).or_insert(Track {
            through: at_ms,
            value,
            fired: false,
            since: at_ms,
        });
        if at_ms < track.through {
            return Err(FeedError::TimeWentBack);
        }
        // 在边界先结算刚好持续满指定时长的旧样本，再应用新值和零时延规则。
        track.advance(key, r, at_ms, &mut self.pending);
        if r.matches(track.value) != r.matches(value) {
            track.since = at_ms;
        }
        track.value = value;
        track.advance(key, r, at_ms, &mut self.pending);
        Ok(())
    }

    pub fn poll(&mut self, now_ms: u64) -> Vec<Alert> {
        for (&key, t) in &mut self.tracks {
            if let Some(&rule) = self.rules.get(&key.rule) {
                t.advance(key, rule, now_ms, &mut self.pending);
            }
        }
        let mut ready = Vec::new();
        self.pending.retain(|a| {
            if a.at_ms <= now_ms {
                ready.push(*a);
                false
            } else {
                true
            }
        });
        ready.sort_by_key(|a| (a.at_ms, a.key));
        ready
    }
    pub(crate) fn valid(&self) -> bool {
        self.rules.iter().all(|(&id, r)| id == r.id)
            && self
                .tracks
                .iter()
                .all(|(k, t)| self.rules.contains_key(&k.rule) && t.since <= t.through)
            && self.pending.iter().all(|a| {
                self.tracks
                    .get(&a.key)
                    .is_some_and(|t| a.at_ms <= t.through)
            })
    }
}
