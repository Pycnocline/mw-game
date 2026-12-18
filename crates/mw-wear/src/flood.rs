use crate::{light_at, WearState};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    East,
    West,
    Up,
    Down,
    North,
    South,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lamp {
    pub tier: u8,
    pub on: bool,
}
impl WearState for Lamp {
    fn valid(&self) -> bool {
        matches!(self.tier, 1 | 2)
    }
}
pub const BEAM_LEN: u32 = 32;
pub fn lamp_power_per_s(tier: u8) -> u32 {
    match tier {
        1 => 1,
        2 => 5,
        _ => 0,
    }
}
/// Whole units consumed since switch-on. Subtract two readings for a partial interval.
pub fn energy_for_ms(tier: u8, ms: u64) -> u64 {
    (u128::from(ms) * u128::from(lamp_power_per_s(tier)) / 1000) as u64
}
impl Lamp {
    pub fn lit_cells(&self, origin: Cell, facing: Dir) -> Vec<(Cell, u8)> {
        match (self.on, self.tier) {
            (true, 1) => vec![(origin, 15)],
            (true, 2) => beam_cells(origin, facing, BEAM_LEN)
                .into_iter()
                .take_while(|(_, v)| *v > 0)
                .collect(),
            _ => Vec::new(),
        }
    }
}
/// Full beam footprint, including the dark tail for removal. Clip at world coordinate bounds.
pub fn beam_cells(origin: Cell, facing: Dir, len: u32) -> Vec<(Cell, u8)> {
    let mut cells = Vec::new();
    for d in 0..len.min(BEAM_LEN) {
        let n = d as i32;
        for u in -1..=1 {
            for v in -1..=1 {
                let (dx, dy, dz) = match facing {
                    Dir::East => (n, u, v),
                    Dir::West => (-n, u, v),
                    Dir::Up => (u, n, v),
                    Dir::Down => (u, -n, v),
                    Dir::North => (u, v, -n),
                    Dir::South => (u, v, n),
                };
                if let (Some(x), Some(y), Some(z)) = (
                    origin.x.checked_add(dx),
                    origin.y.checked_add(dy),
                    origin.z.checked_add(dz),
                ) {
                    cells.push((Cell { x, y, z }, light_at(15, d)));
                }
            }
        }
    }
    cells
}
