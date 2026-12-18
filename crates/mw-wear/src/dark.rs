use crate::{WearError, WearState};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Darkness {
    Standard,
    Dim,
    Black,
}
impl WearState for Darkness {}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ambient {
    pub outdoors: u8,
    pub caves: u8,
}
pub fn min_ambient(d: Darkness) -> Ambient {
    let (outdoors, caves) = match d {
        Darkness::Standard => (4, 2),
        Darkness::Dim => (2, 0),
        Darkness::Black => (0, 0),
    };
    Ambient { outdoors, caves }
}
pub fn set_darkness(cur: Darkness, want: Darkness) -> Result<Darkness, WearError> {
    if want < cur {
        return Err(WearError::OnlyLower);
    }
    Ok(want)
}
pub fn light_at(source: u8, dist: u32) -> u8 {
    u32::from(source.min(15)).saturating_sub(dist) as u8
}
pub const SPAWN_MAX_LIGHT: u8 = 3;
pub fn hostile_may_spawn(block_light: u8, ambient_sky: u8) -> bool {
    block_light.max(ambient_sky) <= SPAWN_MAX_LIGHT
}
pub fn display_light(real: u8, night_vision: bool) -> u8 {
    real.clamp(if night_vision { 8 } else { 0 }, 15)
}
