//! Explored-chunk bitmap per team and dimension, and tile masking.
use crate::palette::UNKNOWN;
use crate::tile::{DecodeError, Tile, TILE};
use std::collections::BTreeMap;

/// Blocks per chunk side.
pub const CHUNK: i32 = 16;
const PAGE: i32 = 16; // chunks per page side
const MAGIC: [u8; 2] = *b"FG";

/// Which chunks a team has visited. Paged 16 x 16 chunks (256 bits) so saves
/// can store and load one region at a time.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FogMap {
    pages: BTreeMap<(i32, i32), [u64; 4]>,
}

fn slot(cx: i32, cz: i32) -> ((i32, i32), usize) {
    let (px, pz) = (cx.div_euclid(PAGE), cz.div_euclid(PAGE));
    let (lx, lz) = (cx.rem_euclid(PAGE) as usize, cz.rem_euclid(PAGE) as usize);
    ((px, pz), lz * PAGE as usize + lx)
}

impl FogMap {
    /// Empty map: nothing explored.
    pub fn new() -> Self {
        Self::default()
    }
    /// Marks a chunk explored. Returns true if it was new.
    pub fn explore(&mut self, cx: i32, cz: i32) -> bool {
        let (page, bit) = slot(cx, cz);
        let w = &mut self.pages.entry(page).or_default()[bit / 64];
        let fresh = *w & (1 << (bit % 64)) == 0;
        *w |= 1 << (bit % 64);
        fresh
    }
    /// True if the chunk has been explored.
    pub fn is_explored(&self, cx: i32, cz: i32) -> bool {
        let (page, bit) = slot(cx, cz);
        self.pages
            .get(&page)
            .is_some_and(|p| p[bit / 64] & (1 << (bit % 64)) != 0)
    }
    /// Number of explored chunks.
    pub fn count(&self) -> u64 {
        self.pages
            .values()
            .flatten()
            .map(|w| u64::from(w.count_ones()))
            .sum()
    }
    /// Bytes, sorted by page, so equal maps give equal bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        for ((px, pz), words) in &self.pages {
            out.extend_from_slice(&px.to_le_bytes());
            out.extend_from_slice(&pz.to_le_bytes());
            words
                .iter()
                .for_each(|w| out.extend_from_slice(&w.to_le_bytes()));
        }
        out
    }
    /// Parses [`FogMap::encode`] output.
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        if b.len() < 2 || b[..2] != MAGIC || (b.len() - 2) % 40 != 0 {
            return Err(DecodeError);
        }
        let mut pages = BTreeMap::new();
        for rec in b[2..].chunks_exact(40) {
            let i = |a: usize| i32::from_le_bytes(rec[a..a + 4].try_into().unwrap());
            let mut words = [0u64; 4];
            for (k, w) in words.iter_mut().enumerate() {
                *w = u64::from_le_bytes(rec[8 + 8 * k..16 + 8 * k].try_into().unwrap());
            }
            if words == [0; 4] || pages.insert((i(0), i(4)), words).is_some() {
                return Err(DecodeError);
            }
        }
        Ok(Self { pages })
    }
}

/// Blanks every cell whose chunk is not explored, so the response carries no
/// terrain for unexplored ground. Coarser levels blank cells covering no
/// explored chunk at all.
pub fn mask_unexplored(tile: &mut Tile, fog: &FogMap) {
    let span = 1i32 << tile.level; // blocks per cell
    let (ox, oz) = (tile.tx * TILE as i32 * span, tile.tz * TILE as i32 * span);
    for cz in 0..TILE {
        for cx in 0..TILE {
            let (x0, z0) = (ox + cx as i32 * span, oz + cz as i32 * span);
            let seen = (x0.div_euclid(CHUNK)..=(x0 + span - 1).div_euclid(CHUNK)).any(|a| {
                (z0.div_euclid(CHUNK)..=(z0 + span - 1).div_euclid(CHUNK))
                    .any(|b| fog.is_explored(a, b))
            });
            if !seen {
                tile.color[cz * TILE + cx] = UNKNOWN;
                tile.rel[cz * TILE + cx] = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explore_and_round_trip() {
        let mut f = FogMap::new();
        assert!(f.explore(-1, 5));
        assert!(!f.explore(-1, 5));
        f.explore(100, -100);
        assert!(f.is_explored(-1, 5) && !f.is_explored(0, 5));
        assert_eq!(f.count(), 2);
        assert_eq!(FogMap::decode(&f.encode()), Ok(f.clone()));
        assert_eq!(f.encode(), FogMap::decode(&f.encode()).unwrap().encode());
        assert!(FogMap::decode(b"FG123").is_err());
    }

    #[test]
    fn masking_removes_unexplored_terrain() {
        let mut t = Tile::empty(0, 0, 0);
        t.color.fill(10);
        t.rel.fill(3);
        let mut f = FogMap::new();
        f.explore(0, 0); // blocks 0..16 x 0..16
        mask_unexplored(&mut t, &f);
        assert_eq!(t.color[0], 10);
        assert_eq!(t.color[16], UNKNOWN);
        assert_eq!(t.color[16 * TILE], UNKNOWN);
        assert_eq!(t.rel[16], 0);
    }
}
