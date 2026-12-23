//! The sun: a day curve and a sky check, both integer and driven by game time.
//!
//! A day is 20 minutes: 2 of sunrise, 8 of day, 2 of sunset, 8 of night. The
//! factory resets each solar source's output at every whole second of game time,
//! so any slicing of time gives the same result.

use mw_world::body::Cell;
use mw_world::{
    coord, delta, BlockAccess, BlockId, BlockPos, ChunkPos, WorldEvent, AIR, CHUNK_SIZE,
};
use std::collections::{BTreeMap, BTreeSet};

pub const DAY_MS: u64 = 1_200_000;
/// Day length with nonzero sunlight (`0..720_000` ms of each [`DAY_MS`] day).
pub const DAYLIGHT_MS: u64 = 720_000;
const RISE_MS: u64 = 120_000;
const NOON_END_MS: u64 = 600_000;
const SET_END_MS: u64 = DAYLIGHT_MS;

/// How a free source gets its output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FreeModel {
    /// Peak output in daylight, nothing at night or without an open sky.
    Sun,
    /// Output from the liquid blocks in the 3x3x3 cells around it, `num / den`
    /// units each, up to the generator's maximum. Liquids are the blocks given to
    /// [`crate::PowerBlocks::register_liquid`].
    Flow { num: u32, den: u32 },
    /// Gusts from [`crate::wind::wind_permille`], nothing without an open sky.
    Wind,
    /// Always the generator's maximum, day and night, sky or not (creative sources).
    Constant,
}

impl FreeModel {
    /// Whether the output needs the cells above the block to be open.
    pub fn uses_sky(self) -> bool {
        matches!(self, FreeModel::Sun | FreeModel::Wind)
    }

    /// Set the output of a source whose output never changes (nothing for the others).
    pub(crate) fn seed(self, grid: &mut mw_power::Grid, source: usize, max: u64) {
        if self == FreeModel::Constant {
            grid.set_free_output(source, max);
        }
    }

    /// Open-sky output at game time `ms`, in thousandths of the maximum.
    pub fn sky_permille(self, ms: u64) -> u64 {
        match self {
            FreeModel::Sun => sun_permille(ms),
            FreeModel::Wind => crate::wind::wind_permille(ms),
            FreeModel::Flow { .. } | FreeModel::Constant => 0,
        }
    }
}

/// Whether game time `ms` is in daytime (nonzero sunlight on the factory clock).
pub fn is_daylight(ms: u64) -> bool {
    ms % DAY_MS < DAYLIGHT_MS
}

/// Next game-time boundary strictly after `ms` where daylight flips on or off.
pub fn next_daylight_edge_ms(ms: u64) -> u64 {
    let day_start = ms / DAY_MS * DAY_MS;
    if ms - day_start < DAYLIGHT_MS {
        day_start.saturating_add(DAYLIGHT_MS)
    } else {
        day_start.saturating_add(DAY_MS)
    }
}

/// Sunlight at game time `ms`, in thousandths of the peak. The day starts at the
/// beginning of sunrise.
pub fn sun_permille(ms: u64) -> u64 {
    let t = ms % DAY_MS;
    if t < RISE_MS {
        t * 1000 / RISE_MS
    } else if t < NOON_END_MS {
        1000
    } else if t < SET_END_MS {
        (SET_END_MS - t) * 1000 / (SET_END_MS - NOON_END_MS)
    } else {
        0
    }
}

/// One-off probe with no remembered terrain. Unknown cells are assumed open.
/// Live panels instead retain observations in `PanelSky` across terrain unloads.
pub fn sky_open(world: &dyn BlockAccess, pos: BlockPos, limit: i32) -> bool {
    (1..=limit).all(|dy| above(world, pos, dy).is_none_or(|b| b == AIR))
}

fn above(world: &dyn BlockAccess, pos: BlockPos, dy: i32) -> Option<BlockId> {
    world.block(BlockPos::new(pos.x, pos.y.checked_add(coord(dy))?, pos.z))
}

/// One bit per cell above the panel. An edit below an unloaded roof may
/// change its own bit but must never erase the roof's bit.
const HEIGHT: i32 = u64::BITS as i32;

#[derive(Default)]
struct Shade {
    mask: u64,
    /// How many cells right above belong to the machine itself.
    own: i32,
}

impl Shade {
    fn set(&mut self, dy: i32, block: BlockId) {
        if dy <= self.own {
            return;
        }
        let bit = 1 << (dy - 1);
        if block == AIR {
            self.mask &= !bit;
        } else {
            self.mask |= bit;
        }
    }

    fn read(&mut self, world: &dyn BlockAccess, pos: BlockPos, first: i32, last: i32) {
        for dy in first.max(1)..=last.min(HEIGHT) {
            if let Some(block) = above(world, pos, dy) {
                self.set(dy, block);
            }
        }
    }
}

/// Index only chunks containing panels. An incoming terrain chunk overlaps
/// at most five panel chunks directly below and including itself.
#[derive(Default)]
pub(crate) struct PanelSky {
    chunks: BTreeMap<ChunkPos, BTreeMap<BlockPos, Shade>>,
    pending: BTreeSet<BlockPos>,
    /// How far each tall machine reaches up from its main cell, so that it never
    /// counts as its own roof.
    tall: BTreeMap<BlockId, i32>,
}

impl PanelSky {
    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty()
    }

    /// Remember which cells `block` takes besides its main one.
    pub fn note_body(&mut self, block: BlockId, cells: &[Cell]) {
        let above = cells.iter().filter(|c| c.at[0] == 0 && c.at[2] == 0);
        if let Some(top) = above.map(|c| c.at[1]).max() {
            self.tall.insert(block, top);
        }
    }

    pub fn add(&mut self, pos: BlockPos, block: BlockId) {
        let own = self.tall.get(&block).copied().unwrap_or(0);
        self.chunks
            .entry(pos.chunk())
            .or_default()
            .entry(pos)
            .or_insert_with(|| {
                self.pending.insert(pos);
                Shade { mask: 0, own }
            });
    }

    pub fn remove(&mut self, pos: BlockPos) {
        let c = pos.chunk();
        if let Some(panels) = self.chunks.get_mut(&c) {
            panels.remove(&pos);
            self.pending.remove(&pos);
            if panels.is_empty() {
                self.chunks.remove(&c);
            }
        }
    }

    /// Every panel and whether its sky is known to be open.
    pub fn panels(&self) -> impl Iterator<Item = (BlockPos, bool)> + '_ {
        let known = move |pos| self.pending.is_empty() || !self.pending.contains(pos);
        self.chunks
            .values()
            .flatten()
            .map(move |(pos, shade)| (*pos, shade.mask == 0 && known(pos)))
    }

    pub fn mask(&self, pos: BlockPos) -> Option<u64> {
        let shade = self.chunks.get(&pos.chunk())?.get(&pos)?;
        (!self.pending.contains(&pos)).then_some(shade.mask)
    }

    pub fn restore(&mut self, pos: BlockPos, mask: u64) {
        if let Some(shade) = self
            .chunks
            .get_mut(&pos.chunk())
            .and_then(|p| p.get_mut(&pos))
        {
            shade.mask = mask;
            self.pending.remove(&pos);
        }
    }

    pub fn refresh(&mut self, world: &dyn BlockAccess, events: &[WorldEvent]) {
        for pos in std::mem::take(&mut self.pending) {
            if let Some(shade) = self
                .chunks
                .get_mut(&pos.chunk())
                .and_then(|p| p.get_mut(&pos))
            {
                shade.read(world, pos, 1, HEIGHT);
            }
        }
        for event in events {
            let c = match *event {
                WorldEvent::ChunkLoaded(c) => c,
                WorldEvent::BlockChanged { pos, .. } => pos.chunk(),
                WorldEvent::ChunkUnloaded(_) => continue,
            };
            for offset in 0..=(HEIGHT + CHUNK_SIZE - 1) / CHUNK_SIZE {
                let below = ChunkPos::new(c.x, c.y - coord(offset), c.z);
                let Some(panels) = self.chunks.get_mut(&below) else {
                    continue;
                };
                if let WorldEvent::BlockChanged { pos, new, .. } = *event {
                    // Apply the event itself even if the chunk was unloaded
                    // before this batch reached the factory.
                    let first = below.origin().y;
                    for y in first..=first + coord(CHUNK_SIZE - 1) {
                        let dy = delta(pos.y, y);
                        if (1..=HEIGHT).contains(&dy) {
                            if let Some(shade) = panels.get_mut(&BlockPos::new(pos.x, y, pos.z)) {
                                shade.set(dy, new);
                            }
                        }
                    }
                } else {
                    for (&pos, shade) in panels {
                        let first = delta(c.origin().y, pos.y);
                        shade.read(world, pos, first, first + CHUNK_SIZE - 1);
                    }
                }
            }
        }
    }
}
