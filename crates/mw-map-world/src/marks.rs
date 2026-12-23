//! Which columns a world event or a change of viewing height can alter.

use crate::{BlockSource, DOWN, UP};
use mw_coord::{coord, Coord};
use mw_map::Sweep;
use mw_world::{ChunkPos, WorldEvent, CHUNK_SIZE};

const SIDE: Coord = coord(CHUNK_SIZE);

fn mark_chunk(sweep: &mut Sweep, x: Coord, z: Coord) {
    let (x, z) = (x * SIDE, z * SIDE);
    sweep.mark_area((x, z), (x + SIDE - 1, z + SIDE - 1));
}

/// Queue the columns `event` can alter. Unloading counts: a column whose top chunk
/// goes away is read again from the chunks still loaded below it.
pub fn mark_event(sweep: &mut Sweep, event: &WorldEvent) {
    match *event {
        WorldEvent::BlockChanged { pos, .. } => {
            sweep.mark_area((pos.x, pos.z), (pos.x, pos.z));
        }
        WorldEvent::ChunkLoaded(c) | WorldEvent::ChunkUnloaded(c) => {
            mark_chunk(sweep, c.x, c.z);
        }
    }
}

/// Queue the columns whose result can differ because the search moved from around
/// `old_y` to `sweep.near_y()`. Only rows that entered or left the searched range
/// matter, so chunk columns with nothing but air or unloaded chunks there are skipped.
/// Call after [`Sweep::aim`].
pub fn mark_height(sweep: &mut Sweep, src: &dyn BlockSource, old_y: i32) {
    let (new_y, radius) = (sweep.near_y(), sweep.radius());
    let Some((cx, cz)) = sweep.center() else {
        return;
    };
    let (lo, hi) = (old_y.min(new_y), old_y.max(new_y));
    if lo == hi {
        return;
    }
    if hi - lo > UP + DOWN {
        return sweep.mark_all();
    }
    let layer = |y: i32| y.div_euclid(CHUNK_SIZE);
    let layers: Vec<i32> = (layer(lo + UP + 1)..=layer(hi + UP))
        .chain(layer(lo - DOWN)..=layer(hi - DOWN - 1))
        .collect();
    let column = |v: Coord| v.div_euclid(SIDE);
    let span = |c: Coord| column(c - coord(radius))..=column(c + coord(radius));
    for z in span(cz) {
        for x in span(cx) {
            let filled = |&y: &i32| {
                let chunk = ChunkPos::new(x, coord(y), z);
                !src.is_air(chunk) && src.block(chunk.origin()).is_some()
            };
            if layers.iter().any(filled) {
                mark_chunk(sweep, x, z);
            }
        }
    }
}
