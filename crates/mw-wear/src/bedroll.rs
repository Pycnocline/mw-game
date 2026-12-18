use crate::WearState;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sleeper {
    pub id: u64,
    pub afk: bool,
    pub in_bed: bool,
}
impl WearState for Sleeper {}
pub fn majority_asleep(players: &[Sleeper]) -> bool {
    let active = players.iter().filter(|p| !p.afk);
    active.clone().filter(|p| p.in_bed).count() > active.count() / 2
}
/// Apply this interval once to the shared production and daylight clock.
/// At morning, or without a valid clock, no skip is needed.
pub fn skip_to_morning(now_ms: u64, day_len_ms: u64, morning_at_ms: u64) -> u64 {
    if morning_at_ms >= day_len_ms {
        return 0;
    }
    let t = now_ms % day_len_ms;
    if t <= morning_at_ms {
        morning_at_ms - t
    } else {
        day_len_ms - t + morning_at_ms
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Roll {
    pub placed_on_ground: bool,
}
impl WearState for Roll {}
impl Roll {
    pub fn unfold() -> Self {
        Self {
            placed_on_ground: true,
        }
    }
    pub fn wake(self, inventory_full: bool) -> Self {
        wake_return(inventory_full)
    }
}
pub fn wake_return(inventory_full: bool) -> Roll {
    Roll {
        placed_on_ground: inventory_full,
    }
}
