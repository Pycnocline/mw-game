//! 玩家种植树苗的确定性形态变化与树冠修剪规则。

use crate::hash::{below, hash3};
use crate::land::Species;
use crate::tree_shapes::Shape;
use crate::trees::covers;
use mw_world::Coord;

const PURPOSE_TREE_SHAPE: u32 = 0x504;
const PURPOSE_TREE_PRUNE: u32 = 0x505;
const CORNER_PRUNE_PERCENT: u64 = 25;

fn mixed_seed(seed: i64, salt: u64) -> i64 {
    seed ^ (salt.wrapping_mul(0x9E37_79B9_7F4A_7C15) as i64)
}

fn pick_shape(species: Species, h: u64) -> Shape {
    let roll = below(h, 100);
    match species {
        Species::Oak if roll < 70 => Shape::Round,
        Species::Oak => Shape::Canopy,
        Species::Birch if roll < 70 => Shape::Slender,
        Species::Birch => Shape::Round,
        Species::Pine | Species::Redwood => Shape::Cone,
        Species::Steam if roll < 60 => Shape::Tall,
        Species::Steam => Shape::Round,
        _ => Shape::Round,
    }
}

/// 玩家种下的树苗长成后占的格子：`(树干, 树叶)`，带确定性树形与树冠变化。
///
/// `salt` 用于区分同一位置不同种植时刻或事件，使重种能获得不同的树高与形态；
/// 相同 `(seed, salt, x, y, z, species)` 始终产生完全相同的坐标集合。
pub fn planted_cells_varied(
    seed: i64,
    salt: u64,
    x: Coord,
    y: Coord,
    z: Coord,
    species: Species,
) -> (Vec<[Coord; 3]>, Vec<[Coord; 3]>) {
    let s = mixed_seed(seed, salt);
    let h = hash3(
        s,
        PURPOSE_TREE_SHAPE,
        i64::from(x),
        i64::from(y),
        i64::from(z),
    );
    let shape = pick_shape(species, h);
    let (min, count) = shape.trunk();
    let trunk = (min + below(h.rotate_left(19), count) as i64) as Coord;
    let top = y - 1 + trunk;
    let logs = (y..=top).map(|ly| [x, ly, z]).collect();
    let crown = shape.crown();
    let max_dy = crown.iter().map(|&(dy, _)| dy).max().unwrap_or(0);
    let mut leaves = Vec::new();
    for &(dy, r) in crown {
        for dz in -r..=r {
            for dx in -r..=r {
                if !covers(1, r, dx, dz) {
                    continue;
                }
                let bx = x + dx as Coord;
                let by = top + dy as Coord;
                let bz = z + dz as Coord;
                let is_outer_corner = r >= 2 && dy != max_dy && dx * dx + dz * dz > r * r;
                if is_outer_corner {
                    let ph = hash3(
                        s,
                        PURPOSE_TREE_PRUNE,
                        i64::from(bx),
                        i64::from(by),
                        i64::from(bz),
                    );
                    if below(ph, 100) < CORNER_PRUNE_PERCENT {
                        continue;
                    }
                }
                leaves.push([bx, by, bz]);
            }
        }
    }
    (logs, leaves)
}
