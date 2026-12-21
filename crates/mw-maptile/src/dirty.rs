//! Dirty-tile tracking with a rate limit, so edits cannot flood the recompute.
use crate::fog::CHUNK;
use crate::tile::{MAX_LEVEL, TILE};
use std::collections::BTreeSet;

/// Identifies a tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TileKey {
    /// Zoom-out level.
    pub level: u8,
    /// Tile x index.
    pub tx: i32,
    /// Tile z index.
    pub tz: i32,
}

/// Dirty set plus a token bucket measured in game or wall milliseconds. Pops
/// come out coarse-last: all level-0 tiles before level 1, and so on, so a
/// parent is never rebuilt before its children.
#[derive(Debug)]
pub struct DirtyQueue {
    dirty: BTreeSet<(u8, i32, i32)>,
    per_second: u32,
    tokens: u64,
    last_ms: u64,
}

impl DirtyQueue {
    /// Queue that releases at most `per_second` tiles per second (burst: one second).
    pub fn new(per_second: u32) -> Self {
        Self {
            dirty: BTreeSet::new(),
            per_second,
            tokens: u64::from(per_second) * 1000,
            last_ms: 0,
        }
    }

    /// Marks the level-0 tile holding block column `(x, z)` and all its parents.
    pub fn mark_block(&mut self, x: i32, z: i32) {
        let (mut tx, mut tz) = (x.div_euclid(TILE as i32), z.div_euclid(TILE as i32));
        for level in 0..=MAX_LEVEL {
            self.dirty.insert((level, tx, tz));
            (tx, tz) = (tx.div_euclid(2), tz.div_euclid(2));
        }
    }

    /// Marks the tiles under a chunk (chunk coordinates, [`CHUNK`] blocks wide).
    pub fn mark_chunk(&mut self, cx: i32, cz: i32) {
        self.mark_block(cx * CHUNK, cz * CHUNK);
    }

    /// Tiles waiting.
    pub fn len(&self) -> usize {
        self.dirty.len()
    }

    /// True when nothing is waiting.
    pub fn is_empty(&self) -> bool {
        self.dirty.is_empty()
    }

    /// Releases the tiles allowed at `now_ms`, finest level first.
    pub fn pop_due(&mut self, now_ms: u64) -> Vec<TileKey> {
        let gained = now_ms.saturating_sub(self.last_ms) * u64::from(self.per_second);
        self.last_ms = self.last_ms.max(now_ms);
        self.tokens = (self.tokens + gained).min(u64::from(self.per_second) * 1000);
        let mut out = Vec::new();
        while self.tokens >= 1000 {
            let Some(&(level, tx, tz)) = self.dirty.iter().next() else {
                break;
            };
            self.dirty.remove(&(level, tx, tz));
            self.tokens -= 1000;
            out.push(TileKey { level, tx, tz });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_parents_and_negative_coordinates() {
        let mut q = DirtyQueue::new(100);
        q.mark_block(-1, -1);
        assert_eq!(q.len(), 5);
        let keys = q.pop_due(0);
        assert_eq!(
            keys[0],
            TileKey {
                level: 0,
                tx: -1,
                tz: -1
            }
        );
        assert_eq!(
            keys[4],
            TileKey {
                level: 4,
                tx: -1,
                tz: -1
            }
        );
    }

    #[test]
    fn rate_limit_releases_slowly_and_dedups() {
        let mut q = DirtyQueue::new(2);
        for i in 0..4 {
            q.mark_block(i * 64 * 32, 0);
            q.mark_block(i * 64 * 32, 0);
        }
        assert_eq!(q.pop_due(0).len(), 2);
        assert_eq!(q.pop_due(0).len(), 0);
        assert_eq!(q.pop_due(500).len(), 1);
        assert_eq!(q.pop_due(1500).len(), 2);
    }
}
