use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Challenge {
    LowEnergy { limit: u64 },
    NoTool { tool: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Award {
    pub id: String,
    pub day: u32,
    pub player: u64,
    pub event_id: Option<u64>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChallengeEvent {
    Failed { id: String, phase: u8 },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Attempt {
    phase: u8,
    used: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trophies {
    challenges: BTreeMap<String, Challenge>,
    awarded: BTreeMap<String, Award>,
    enrolled: BTreeMap<String, Attempt>,
    failed: BTreeMap<String, u8>,
    finished: Option<u8>,
}

impl Trophies {
    pub fn new(challenges: impl IntoIterator<Item = (String, Challenge)>) -> Self {
        Self {
            challenges: challenges.into_iter().collect(),
            ..Self::default()
        }
    }
    pub fn award(&self, id: &str) -> Option<&Award> {
        self.awarded.get(id)
    }
    pub fn milestone(&mut self, id: &str, event_id: u64, day: u32, player: u64) -> Option<Award> {
        if self.challenges.contains_key(id) || self.awarded.contains_key(id) {
            return None;
        }
        let award = Award {
            id: id.into(),
            day,
            player,
            event_id: Some(event_id),
        };
        self.awarded.insert(id.into(), award.clone());
        Some(award)
    }
    pub fn enroll(&mut self, id: &str, phase: u8) -> bool {
        if !self.challenges.contains_key(id)
            || self.awarded.contains_key(id)
            || self.enrolled.contains_key(id)
            || self.failed.get(id).is_some_and(|p| *p >= phase)
            || self.finished.is_some_and(|p| p >= phase)
        {
            return false;
        }
        self.enrolled.insert(id.into(), Attempt { phase, used: 0 });
        true
    }

    /// used 是本次新增消耗。恰好达到上限仍有资格。
    pub fn on_energy(&mut self, phase: u8, used: u64) -> Vec<ChallengeEvent> {
        self.observe(phase, |c, a| {
            let Challenge::LowEnergy { limit } = c else {
                return false;
            };
            if a.used.checked_add(used).is_none_or(|sum| sum > *limit) {
                return true;
            }
            a.used += used;
            false
        })
    }
    pub fn on_tool(&mut self, phase: u8, key: &str) -> Vec<ChallengeEvent> {
        self.observe(
            phase,
            |c, _| matches!(c,Challenge::NoTool{tool} if tool==key),
        )
    }
    fn observe(
        &mut self,
        phase: u8,
        fail: impl Fn(&Challenge, &mut Attempt) -> bool,
    ) -> Vec<ChallengeEvent> {
        let mut events = Vec::new();
        self.enrolled.retain(|id, a| {
            if a.phase == phase && self.challenges.get(id).is_some_and(|c| fail(c, a)) {
                events.push(ChallengeEvent::Failed {
                    id: id.clone(),
                    phase,
                });
                self.failed.insert(id.clone(), phase);
                false
            } else {
                true
            }
        });
        events
    }
    pub fn finish_phase(&mut self, phase: u8, day: u32, player: u64) -> Vec<Award> {
        if self.finished.is_some_and(|p| p >= phase) {
            return vec![];
        }
        self.finished = Some(phase);
        let mut awards = Vec::new();
        self.enrolled.retain(|id, a| {
            if a.phase == phase {
                let award = Award {
                    id: id.clone(),
                    day,
                    player,
                    event_id: None,
                };
                self.awarded.insert(id.clone(), award.clone());
                awards.push(award);
            }
            a.phase > phase
        });
        awards
    }
    pub(crate) fn valid(&self) -> bool {
        self.enrolled.iter().all(|(id, a)| {
            !self.awarded.contains_key(id)
                && self.failed.get(id).is_none_or(|p| *p < a.phase)
                && self.finished.is_none_or(|p| p < a.phase)
                && match self.challenges.get(id) {
                    Some(Challenge::LowEnergy { limit }) => a.used <= *limit,
                    Some(Challenge::NoTool { .. }) => a.used == 0,
                    None => false,
                }
        }) && self
            .awarded
            .iter()
            .all(|(id, a)| *id == a.id && self.challenges.contains_key(id) == a.event_id.is_none())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoticeQueue {
    seen: BTreeSet<u64>,
    queue: VecDeque<(u64, String)>,
}
impl NoticeQueue {
    pub fn push(&mut self, event_id: u64, text: &str) -> bool {
        if !self.seen.insert(event_id) {
            return false;
        }
        self.queue.push_back((event_id, text.into()));
        true
    }
    pub fn pop(&mut self) -> Option<(u64, String)> {
        self.queue.pop_front()
    }
}
