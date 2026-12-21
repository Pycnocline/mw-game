//! The tile value and its byte format.
use crate::palette::UNKNOWN;

/// Cells per tile side.
pub const TILE: usize = 64;
/// Highest zoom-out level. Level 0 is one block per cell.
pub const MAX_LEVEL: u8 = 4;
const MAGIC: [u8; 2] = *b"MT";
const VERSION: u8 = 1;

/// One 64 x 64 tile. `tx`/`tz` count tiles at this level; the tile covers
/// `64 << level` blocks per side starting at `tx * (64 << level)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tile {
    /// Zoom-out level, 0..=[`MAX_LEVEL`].
    pub level: u8,
    /// Tile x index at this level.
    pub tx: i32,
    /// Tile z index at this level.
    pub tz: i32,
    /// Height that a relative height of 0 stands for.
    pub base: i32,
    /// Palette index per cell, row-major by z then x. 0 is [`UNKNOWN`].
    pub color: Vec<u8>,
    /// Height minus `base`, clamped to 0..=255. Meaningless where unknown.
    pub rel: Vec<u8>,
}

/// Why bytes are not a valid tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodeError;

impl Tile {
    /// A tile with no data at all.
    pub fn empty(level: u8, tx: i32, tz: i32) -> Self {
        Self {
            level,
            tx,
            tz,
            base: 0,
            color: vec![UNKNOWN; TILE * TILE],
            rel: vec![0; TILE * TILE],
        }
    }

    /// True when no cell has data.
    pub fn is_blank(&self) -> bool {
        self.color.iter().all(|c| *c == UNKNOWN)
    }

    /// Bytes: header (magic, version, level, tx, tz, base) then run-length
    /// pairs `(count - 1, colour, rel)`. Equal tiles give equal bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(1024);
        out.extend_from_slice(&MAGIC);
        out.push(VERSION);
        out.push(self.level);
        for v in [self.tx, self.tz, self.base] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        let mut i = 0;
        while i < self.color.len() {
            let cell = (
                self.color[i],
                if self.color[i] == UNKNOWN {
                    0
                } else {
                    self.rel[i]
                },
            );
            let mut n = 1;
            while i + n < self.color.len() && n < 256 {
                let j = i + n;
                if (
                    self.color[j],
                    if self.color[j] == UNKNOWN {
                        0
                    } else {
                        self.rel[j]
                    },
                ) != cell
                {
                    break;
                }
                n += 1;
            }
            out.extend_from_slice(&[(n - 1) as u8, cell.0, cell.1]);
            i += n;
        }
        out
    }

    /// Parses [`Tile::encode`] output; anything malformed is rejected.
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        if b.len() < 18 || b[..2] != MAGIC || b[2] != VERSION || b[3] > MAX_LEVEL {
            return Err(DecodeError);
        }
        let int = |at: usize| i32::from_le_bytes(b[at..at + 4].try_into().unwrap());
        let mut t = Tile::empty(b[3], int(4), int(8));
        t.base = int(12);
        let (mut at, mut run) = (0usize, b[16..].chunks_exact(3));
        for r in &mut run {
            let n = usize::from(r[0]) + 1;
            if at + n > TILE * TILE || (r[1] > 252) || (r[1] == UNKNOWN && r[2] != 0) {
                return Err(DecodeError);
            }
            t.color[at..at + n].fill(r[1]);
            t.rel[at..at + n].fill(r[2]);
            at += n;
        }
        if at != TILE * TILE || !run.remainder().is_empty() {
            return Err(DecodeError);
        }
        Ok(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_decode_round_trip() {
        let mut t = Tile::empty(2, -3, 7);
        t.base = -12;
        for i in 0..TILE * TILE {
            t.color[i] = (i / 100) as u8 + 1;
            t.rel[i] = (i % 7) as u8;
        }
        assert_eq!(Tile::decode(&t.encode()), Ok(t));
    }

    #[test]
    fn blank_tile_is_tiny_and_bad_bytes_fail() {
        let t = Tile::empty(0, 0, 0);
        assert!(t.encode().len() < 100);
        assert!(t.is_blank());
        assert_eq!(Tile::decode(&[]), Err(DecodeError));
        let mut b = t.encode();
        b.pop();
        assert_eq!(Tile::decode(&b), Err(DecodeError));
    }
}
