use crate::PlayerId;
use mw_world::{BlockPos, Coord};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub const HOME_WARMUP_MS: u64 = 10_000;
pub const HOME_COOLDOWN_MS: u64 = 600_000;

#[derive(Debug, PartialEq, Eq)]
pub enum HomeError {
    NoHome,
    Cooling { remaining_ms: u64 },
    Busy,
    TimeOverflow,
}
#[derive(Debug, PartialEq, Eq)]
pub enum HomeEvent {
    None,
    Teleport(BlockPos),
}

#[derive(Default, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Home {
    at: [Coord; 3],
    ready: Option<u64>,
    until: u64,
}

#[derive(Default, Debug)]
pub struct Homes(BTreeMap<PlayerId, Home>);
impl Homes {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_home(&mut self, p: PlayerId, at: BlockPos) {
        let state = self.0.entry(p).or_default();
        state.at = [at.x, at.y, at.z];
        // Never transfer a running warmup to a different destination.
        state.ready = None;
    }
    pub fn begin(&mut self, p: PlayerId, now_ms: u64) -> Result<(), HomeError> {
        let home = self.0.get_mut(&p).ok_or(HomeError::NoHome)?;
        if home.ready.is_some() {
            return Err(HomeError::Busy);
        }
        if now_ms < home.until {
            return Err(HomeError::Cooling {
                remaining_ms: home.until - now_ms,
            });
        }
        let ready = now_ms
            .checked_add(HOME_WARMUP_MS)
            .ok_or(HomeError::TimeOverflow)?;
        ready
            .checked_add(HOME_COOLDOWN_MS)
            .ok_or(HomeError::TimeOverflow)?;
        home.ready = Some(ready);
        Ok(())
    }
    pub fn on_damage(&mut self, p: PlayerId) {
        if let Some(h) = self.0.get_mut(&p) {
            h.ready = None
        }
    }
    pub fn poll(&mut self, p: PlayerId, now_ms: u64) -> HomeEvent {
        let Some(h) = self.0.get_mut(&p) else {
            return HomeEvent::None;
        };
        if let Some(ready) = h.ready.filter(|&t| t <= now_ms) {
            h.ready = None;
            h.until = ready + HOME_COOLDOWN_MS;
            let [x, y, z] = h.at;
            return HomeEvent::Teleport(BlockPos::new(x, y, z));
        }
        HomeEvent::None
    }
    pub fn cooldown_left_ms(&self, p: PlayerId, now_ms: u64) -> u64 {
        self.0.get(&p).map_or(0, |h| h.until.saturating_sub(now_ms))
    }
    pub fn to_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(&(1u8, self.0.iter().collect::<Vec<_>>())).expect("finite home data")
    }
    pub fn from_bytes(b: &[u8]) -> Result<Self, String> {
        let (v, entries): (u8, Vec<(PlayerId, Home)>) =
            serde_json::from_slice(b).map_err(|e| e.to_string())?;
        if v != 1 {
            return Err("unknown home version".into());
        }
        let mut out = Self::new();
        for (id, h) in entries {
            if h.ready.is_some_and(|r| {
                r.saturating_sub(HOME_WARMUP_MS) < h.until
                    || r < HOME_WARMUP_MS
                    || r.checked_add(HOME_COOLDOWN_MS).is_none()
            }) {
                return Err("invalid home clock".into());
            }
            if out.0.insert(id, h).is_some() {
                return Err("duplicate player".into());
            }
        }
        Ok(out)
    }
}
