//! 轨道升降塔的单工位时序与气态轨道位抽吸表。

use crate::{names, wrr::Weighted, Part};
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ClumpType {
    pub name: String,
    pub range: (u32, u32),
    pub weight: u32,
    pub comp: Vec<Part>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trip {
    pub kind: usize,
    pub start_ms: u64,
    pub end_ms: u64,
    pub blocks: u32,
}

pub fn trip_ms(d: u32) -> u64 {
    (2 * u64::from(d) + 20) * 1000
}

pub fn drill_bits_milli(trips: u64) -> u64 {
    trips.saturating_mul(125)
}

fn sequence(types: &[ClumpType], d: u32) -> Weighted {
    Weighted::new(
        types
            .iter()
            .map(|t| {
                if (1..=100).contains(&d) && (t.range.0..=t.range.1).contains(&d) {
                    t.weight
                } else {
                    0
                }
            })
            .collect(),
    )
}

/// 按完成时间截断。变更只在下一次出发前生效，无候选则等到下一次变更。
pub fn schedule(types: &[ClumpType], d0: u32, changes: &[(u64, u32)], until_ms: u64) -> Vec<Trip> {
    let mut changes = changes.to_vec();
    changes.sort_by_key(|c| c.0);
    let mut changes = changes.into_iter().peekable();
    let mut d = d0;
    let mut w = sequence(types, d);
    let mut trips = vec![];
    let mut now = 0;
    while now < until_ms {
        while let Some((_, next)) = changes.next_if(|c| c.0 <= now) {
            if d != next {
                d = next;
                w = sequence(types, d);
            }
        }
        let Some(kind) = w.next() else {
            let Some((at, _)) = changes.peek() else {
                break;
            };
            now = *at;
            continue;
        };
        let Some(end_ms) = now.checked_add(trip_ms(d)).filter(|t| *t <= until_ms) else {
            break;
        };
        trips.push(Trip {
            kind,
            start_ms: now,
            end_ms,
            blocks: 64,
        });
        now = end_ms;
    }
    trips
}

/// 气态轨道位限定在深外域和浮礁带，每个深度返回流体名和每周期份数。
pub fn siphon(region: &str, depth: u8) -> Option<(&'static str, u32)> {
    if !matches!(region, "deep" | "reef") {
        return None;
    }
    let slot = usize::from(depth.checked_sub(1)?);
    let fluid = *[names::GAS, names::NEAR, names::FAR, names::DEEP].get(slot)?;
    Some((fluid, 400 << slot))
}
