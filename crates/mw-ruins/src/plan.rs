use crate::{scatter, Rolls};
use mw_worldgen::terrain::HeightSource;

const SITE: u32 = 0x5255_0000;
const ROOMS: u32 = SITE + 0x100;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct RuinConfig {
    pub cell: i64,
    pub margin: i64,
    pub present: u16,
    pub min_surface: i64,
    pub max_slope: i64,
}

impl Default for RuinConfig {
    fn default() -> Self {
        Self {
            cell: 128,
            margin: 24,
            present: 3000,
            min_surface: 64,
            max_slope: 6,
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Anchor {
    pub x: i64,
    pub z: i64,
    pub surface: i64,
}

pub const fn ruin_reach() -> i64 {
    9
}

pub fn anchor_in_cell(
    cfg: &RuinConfig,
    r: &dyn Rolls,
    h: &dyn HeightSource,
    seed: i64,
    cx: i64,
    cz: i64,
) -> Option<Anchor> {
    let roll = |slot| r.roll(SITE + slot, cx, 0, cz);
    if roll(0) >= cfg.present || cfg.max_slope < 0 {
        return None;
    }
    let d = ruin_reach();
    let (x, z) = scatter(cfg.cell, cfg.margin, d, cx, cz, roll(1), roll(2))?;
    let surface = h.surface(seed, x, z);
    if surface < cfg.min_surface {
        return None;
    }
    surface.checked_sub(24)?;
    surface.checked_add(3)?;
    let (mut min, mut max) = (surface, surface);
    for dx in [-d, 0, d] {
        for dz in [-d, 0, d] {
            if dx == 0 && dz == 0 {
                continue;
            }
            let y = h.surface(seed, x + dx, z + dz);
            min = min.min(y);
            max = max.max(y);
        }
    }
    (max.abs_diff(min) <= cfg.max_slope as u64).then_some(Anchor { x, z, surface })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerPlan {
    pub k: u8,
    pub arrival: u8,
    pub stair: Option<u8>,
    pub door: Option<u8>,
    pub chests: [u8; 2],
    pub opened: Vec<(u8, u8)>,
    pub hidden: Option<(u8, u8)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuinPlan {
    pub id: u64,
    pub anchor: Anchor,
    pub layers: [LayerPlan; 4],
}

pub fn plan_ruin(a: Anchor, r: &dyn Rolls, cx: i64, cz: i64) -> RuinPlan {
    // 五次独立判定合成箱子的稳定键。箱子本身不依赖整个单元的生成顺序。
    let id = (0..5).fold(0u64, |acc, i| {
        acc.wrapping_mul(10000)
            .wrapping_add(u64::from(r.roll(SITE + 10 + i, cx, a.surface, cz)))
    });
    let mut arrival = 4;
    let layers = std::array::from_fn(|i| {
        let k = i as u8 + 1;
        let roll = |slot| usize::from(r.roll(ROOMS + slot, cx, i64::from(k), cz));
        let stair = (k < 4).then(|| (arrival + 1 + (roll(0) % 8) as u8) % 9);
        let mut candidates: Vec<u8> = (0..9)
            .filter(|&room| room != arrival && Some(room) != stair)
            .collect();
        let chests =
            std::array::from_fn(|n| candidates.remove(roll(1 + n as u32) % candidates.len()));
        let mut opened = vec![];
        let mut closed = vec![];
        for (n, pair) in [(0, 3), (1, 4), (4, 7), (5, 8)].into_iter().enumerate() {
            if roll(3 + n as u32) % 2 == 0 {
                opened.push(pair);
            } else {
                closed.push(pair);
            }
        }
        let hidden =
            (k > 1 && !closed.is_empty() && roll(7) < 2500).then(|| closed[roll(8) % closed.len()]);
        let layer = LayerPlan {
            k,
            arrival,
            stair,
            door: (k > 1).then_some(k - 1),
            chests,
            opened,
            hidden,
        };
        if let Some(next) = stair {
            arrival = next;
        }
        layer
    });
    RuinPlan {
        id,
        anchor: a,
        layers,
    }
}
