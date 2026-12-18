use crate::{
    observation::Snapshot, validate, Fire, Observation, Recipes, Rule, RuleError, Skip, StepOut,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const DAY: u64 = 86_400_000;
const VERSION: u8 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    rule: Rule,
    last_fire: Option<u64>,
    today: u32,
    reported: bool,
}

impl Record {
    fn valid(&self, now: Option<u64>) -> bool {
        let Some(last) = self.last_fire else {
            return self.today == 0 && !self.reported;
        };
        let Some(now) = now else {
            return false;
        };
        last <= now
            && self.today <= self.rule.daily_budget
            && (self.today > 0) == (last / DAY == now / DAY)
            && u64::from(self.today.saturating_sub(1)) <= (last % DAY) / self.rule.cooldown_ms
            && (!self.reported
                || (self.today == self.rule.daily_budget && now - last >= self.rule.cooldown_ms))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    records: Vec<Record>,
    paused: BTreeSet<u64>,
    bases: BTreeMap<u32, Snapshot>,
    last_step: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Engine(State);

impl Engine {
    /// For a rule set already accepted by validate. Use try_new when loading
    /// user-authored declarations directly from a recipe catalog.
    pub fn new(mut rules: Vec<Rule>) -> Self {
        rules.sort_by_key(|r| r.id);
        let records = rules
            .into_iter()
            .map(|rule| Record {
                rule,
                last_fire: None,
                today: 0,
                reported: false,
            })
            .collect();
        Self(State {
            records,
            paused: BTreeSet::new(),
            bases: BTreeMap::new(),
            last_step: None,
        })
    }

    pub fn try_new(rules: Vec<Rule>, recipes: &dyn Recipes) -> Result<Self, RuleError> {
        let engine = Self::new(rules);
        engine.check(Some(recipes))?;
        Ok(engine)
    }

    pub fn observe(&mut self, base: u32, obs: Observation) {
        self.0.bases.entry(base).or_default().apply(obs);
    }

    pub fn pause_owner(&mut self, owner: u64) {
        self.0.paused.insert(owner);
    }
    pub fn resume_owner(&mut self, owner: u64) {
        self.0.paused.remove(&owner);
    }

    /// Evaluate a single observation snapshot. No action feeds back into this
    /// step. Calls earlier than the last game time cannot reset daily budgets.
    pub fn step(&mut self, now_ms: u64) -> StepOut {
        let mut out = StepOut::default();
        let s = &mut self.0;
        if s.last_step.is_some_and(|t| t > now_ms) {
            return out;
        }
        let new_day = s.last_step.is_some_and(|t| t / DAY != now_ms / DAY);
        s.last_step = Some(now_ms);
        for record in &mut s.records {
            if new_day {
                record.today = 0;
                record.reported = false;
            }
            let r = &record.rule;
            if !r.enabled
                || s.paused.contains(&r.owner)
                || !s.bases.get(&r.base).is_some_and(|base| base.holds(&r.when))
                || record.last_fire.is_some_and(|t| now_ms - t < r.cooldown_ms)
            {
                continue;
            }
            if record.today >= r.daily_budget {
                if !record.reported {
                    out.skipped.push((r.id, Skip::BudgetExhausted));
                    record.reported = true;
                }
                continue;
            }
            record.last_fire = Some(now_ms);
            record.today += 1;
            out.fires.push(Fire {
                rule: r.id,
                base: r.base,
                owner: r.owner,
                actions: r.then.clone(),
            });
        }
        out
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = vec![VERSION];
        serde_json::to_writer(&mut bytes, &self.0)
            .expect("writing fixed rule records into a vector");
        bytes
    }

    /// Recheck structural constraints and clock consistency. Recipe metadata
    /// lives outside the save. Use decode_checked to revalidate item edges.
    pub fn decode(b: &[u8]) -> Result<Self, RuleError> {
        let Some((&VERSION, data)) = b.split_first() else {
            return Err(RuleError::InvalidState);
        };
        let state = serde_json::from_slice(data).map_err(|_| RuleError::InvalidState)?;
        let engine = Self(state);
        engine.check(None)?;
        // Reject duplicate map entries and other noncanonical record forms.
        if engine.encode() != b {
            return Err(RuleError::InvalidState);
        }
        Ok(engine)
    }

    pub fn decode_checked(b: &[u8], recipes: &dyn Recipes) -> Result<Self, RuleError> {
        let engine = Self::decode(b)?;
        engine.check(Some(recipes))?;
        Ok(engine)
    }

    fn check(&self, recipes: Option<&dyn Recipes>) -> Result<(), RuleError> {
        let s = &self.0;
        let groups = validate::groups(s.records.iter().map(|record| &record.rule))?;
        if !s.records.is_sorted_by_key(|rec| rec.rule.id)
            || s.records.iter().any(|r| !r.valid(s.last_step))
        {
            return Err(RuleError::InvalidState);
        }
        if let Some(recipes) = recipes {
            for group in groups.values() {
                validate::check_edges(group, recipes)?;
            }
        }
        Ok(())
    }
}
