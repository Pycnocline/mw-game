use mw_coord::Coord;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuardLink {
    pub block: String,
    pub creature: String,
}

pub const ANGER_RADIUS: u32 = 16;
pub const ANGER_MS: u64 = 60_000;
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AngerBoard {
    pub(crate) until: BTreeMap<u64, u64>,
}
impl AngerBoard {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn on_dig(
        &mut self,
        links: &[GuardLink],
        block: &str,
        at: [Coord; 3],
        creatures: &[(u64, &str, [Coord; 3])],
        now_ms: u64,
    ) -> Vec<u64> {
        let Some(guard) = Self::warning(links, block) else {
            return Vec::new();
        };
        let mut targets = BTreeSet::new();
        self.until.retain(|_, expiry| *expiry > now_ms);
        for &(id, kind, pos) in creatures {
            if kind == guard && crate::within(pos, at, ANGER_RADIUS).is_some() {
                let end = self.until.entry(id).or_default();
                *end = (*end).max(now_ms.saturating_add(ANGER_MS));
                targets.insert(id);
            }
        }
        targets.into_iter().collect()
    }
    pub fn is_hostile(&self, id: u64, now_ms: u64) -> bool {
        self.until.get(&id).is_some_and(|&until| now_ms < until)
    }
    pub fn warning<'a>(links: &'a [GuardLink], block: &str) -> Option<&'a str> {
        links
            .iter()
            .find(|l| l.block == block)
            .map(|l| l.creature.as_str())
    }
}
