//! Building tiles from columns and from child tiles.
use crate::palette::{quantize, UNKNOWN};
use crate::tile::{Tile, MAX_LEVEL, TILE};
use mw_map::MapSource;

const WATER: [u8; 3] = [48, 92, 168];

fn shade(c: mw_map::Column) -> [u8; 3] {
    if c.water == 0 {
        return c.color;
    }
    let k = u32::from(c.water.min(8)) * 6; // up to 48 / 64 of water colour
    let mix = |a: u8, b: u8| ((u32::from(a) * (64 - k) + u32::from(b) * k) / 64) as u8;
    [
        mix(c.color[0], WATER[0]),
        mix(c.color[1], WATER[1]),
        mix(c.color[2], WATER[2]),
    ]
}

fn finish(mut t: Tile, heights: &[Option<i32>]) -> Tile {
    let known = heights.iter().flatten();
    t.base = known.clone().min().copied().unwrap_or(0);
    for (i, h) in heights.iter().enumerate() {
        match h {
            Some(h) => t.rel[i] = (*h - t.base).clamp(0, 255) as u8,
            None => t.color[i] = UNKNOWN,
        }
    }
    t
}

/// Level-0 tile (one block per cell). Unloaded columns stay unknown. The
/// source must never generate terrain; this function only reads.
pub fn build_level0(src: &dyn MapSource, tx: i32, tz: i32, near_y: i32) -> Tile {
    let mut t = Tile::empty(0, tx, tz);
    let mut heights = vec![None; TILE * TILE];
    for cz in 0..TILE {
        for cx in 0..TILE {
            let (x, z) = (tx * TILE as i32 + cx as i32, tz * TILE as i32 + cz as i32);
            if let Some(c) = src.column(x, z, near_y) {
                let i = cz * TILE + cx;
                t.color[i] = quantize(shade(c));
                heights[i] = Some(c.height);
            }
        }
    }
    finish(t, &heights)
}

/// Level `L + 1` tile from the four level-`L` tiles `[nw, ne, sw, se]` (x
/// grows east, z grows south). Each merged cell takes the tallest known
/// child cell, first in reading order on ties. `None` children are unknown.
/// Returns `None` when `level` is already [`MAX_LEVEL`].
pub fn merge(level: u8, tx: i32, tz: i32, kids: [Option<&Tile>; 4]) -> Option<Tile> {
    if level >= MAX_LEVEL {
        return None;
    }
    let mut t = Tile::empty(level + 1, tx, tz);
    let mut heights = vec![None; TILE * TILE];
    let abs = |k: &Tile, i: usize| k.base + i32::from(k.rel[i]);
    for cz in 0..TILE {
        for cx in 0..TILE {
            let mut best: Option<(i32, u8)> = None;
            for (dz, dx) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                let (sz, sx) = (cz * 2 + dz, cx * 2 + dx);
                let (q, i) = ((sz / TILE) * 2 + sx / TILE, (sz % TILE) * TILE + sx % TILE);
                let Some(k) = kids[q] else { continue };
                if k.level != level || k.color[i] == UNKNOWN {
                    continue;
                }
                let h = abs(k, i);
                if best.is_none_or(|(bh, _)| h > bh) {
                    best = Some((h, k.color[i]));
                }
            }
            if let Some((h, c)) = best {
                t.color[cz * TILE + cx] = c;
                heights[cz * TILE + cx] = Some(h);
            }
        }
    }
    Some(finish(t, &heights))
}

#[cfg(test)]
mod tests;
