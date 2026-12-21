use crate::{ruin_reach, ArchiveKind, LayerPlan, Rolls, RuinPlan};

const MARKER: u32 = 0x5255_0200;
const CRACK: u32 = MARKER + 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuinBlock {
    Air,
    Brick,
    BrickCracked,
    Floor,
    Pillar,
    Stair,
    Chest,
    Marker,
    Door(u8),
    HiddenDoor,
    Archive(ArchiveKind),
}

use RuinBlock::*;

fn wall(layer: &LayerPlan, u: i64, v: i64, height: i64) -> Option<RuinBlock> {
    if u % 6 == 0 && v % 6 == 0 {
        return Some(Pillar);
    }
    if height > 2 {
        return None;
    }
    // 蛇形的横向通道；纵向只在每行的终点常开。
    if (u == 6 || u == 12) && v % 6 == 3 {
        return Some(Air);
    }
    if (v == 6 || v == 12) && u % 6 == 3 {
        let room = ((v / 6 - 1) * 3 + u / 6) as u8;
        let pair = (room, room + 3);
        if room == 2 || room == 3 || layer.opened.contains(&pair) {
            return Some(Air);
        }
        if layer.hidden == Some(pair) {
            return Some(HiddenDoor);
        }
    }
    None
}

/// None 保留原有方块。所有要求挖空的位置显式返回 Air，覆盖先前地形和树木。
pub fn ruin_block_at(p: &RuinPlan, r: &dyn Rolls, x: i64, y: i64, z: i64) -> Option<RuinBlock> {
    let a = p.anchor;
    if x.abs_diff(a.x) > 9 || z.abs_diff(a.z) > 9 {
        return None;
    }
    let u = x - a.x + ruin_reach();
    let v = z - a.z + ruin_reach();
    let depth = a.surface.checked_sub(y)?;
    let center = (8..=10).contains(&u) && (8..=10).contains(&v);
    match depth {
        -3..=-1 if center => {
            let ring = u != 9 || v != 9;
            return Some(if ring && (depth == -1 || r.roll(MARKER, x, y, z) < 7000) {
                Marker
            } else {
                Air
            });
        }
        0..=3 => return center.then_some(Air),
        4..=24 => {}
        _ => return None,
    }
    let room = (v / 6 * 3 + u / 6) as u8;
    let (dx, dz) = (u % 6 - 3, v % 6 - 3);
    let plate = (depth - 4) / 5;
    let offset = (depth - 4) % 5;
    if offset == 0 {
        if plate == 0 && center {
            return Some(Air);
        }
        if (1..4).contains(&plate) && dx.abs() <= 1 && dz.abs() <= 1 {
            let lower = &p.layers[plate as usize];
            if room == lower.arrival {
                return Some(Door(lower.door?));
            }
        }
        return Some(Floor);
    }
    let layer = &p.layers[plate as usize];
    let height = 5 - offset;
    if u % 6 == 0 || v % 6 == 0 {
        return wall(layer, u, v, height).or_else(|| {
            Some(if r.roll(CRACK, x, y, z) < 1500 {
                BrickCracked
            } else {
                Brick
            })
        });
    }
    if room == layer.arrival && (dx, dz) == (-1, 0) {
        return Some(Stair);
    }
    if height == 1 && dx == 0 && dz == 0 {
        if layer.chests.contains(&room) {
            return Some(Chest);
        }
        if layer.archive == Some(room) {
            return Some(Archive(ArchiveKind::of_layer(layer.k)?));
        }
    }
    Some(Air)
}
