//! Flow arrows: a player-set direction on single conduit cells.
//!
//! An arrow says "this cell flows toward that neighbouring cell". A run takes
//! its direction from its arrows; a run with none keeps the default rule
//! ([`ContainerFirst`]). Arrows live in a map beside the tag map, so they cost
//! no block ids, and they are saved with the world.

use crate::net::{ContainerFirst, Direction};
use mw_world::BlockPos;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Arrows {
    to: BTreeMap<BlockPos, BlockPos>,
}

impl Arrows {
    /// Points `cell` at `toward`. Only the six neighbours are legal; anything
    /// else is refused and nothing changes.
    pub fn set(&mut self, cell: BlockPos, toward: BlockPos) -> bool {
        let d = (toward.x - cell.x).abs() + (toward.y - cell.y).abs() + (toward.z - cell.z).abs();
        if d != 1 {
            return false;
        }
        self.to.insert(cell, toward) != Some(toward)
    }

    /// Takes the arrow off. True when there was one.
    pub fn clear(&mut self, cell: BlockPos) -> bool {
        self.to.remove(&cell).is_some()
    }

    pub fn get(&self, cell: BlockPos) -> Option<BlockPos> {
        self.to.get(&cell).copied()
    }

    pub fn len(&self) -> usize {
        self.to.len()
    }

    pub fn is_empty(&self) -> bool {
        self.to.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (BlockPos, BlockPos)> + '_ {
        self.to.iter().map(|(&a, &b)| (a, b))
    }

    /// Bytes for a save: a version byte, a count, then `from` and `to` as
    /// coordinates in the [`mw_coord::put`] format.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![1];
        out.extend_from_slice(&(self.to.len() as u32).to_le_bytes());
        for (a, b) in self.iter() {
            mw_coord::put3(&mut out, [a.x, a.y, a.z]);
            mw_coord::put3(&mut out, [b.x, b.y, b.z]);
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.first() != Some(&1) {
            return Err("箭头存档版本不认识".into());
        }
        let (n, mut rest) = bytes[1..].split_first_chunk().ok_or("箭头存档被截断")?;
        let mut out = Arrows::default();
        for _ in 0..u32::from_le_bytes(*n) {
            let mut end = || -> Result<BlockPos, String> {
                let [x, y, z] = mw_coord::take3(&mut rest).map_err(|e| e.to_string())?;
                Ok(BlockPos::new(x, y, z))
            };
            if !out.set(end()?, end()?) {
                return Err("箭头存档里有不相邻的箭头".into());
            }
        }
        if !rest.is_empty() {
            return Err("箭头存档长度不对".into());
        }
        Ok(out)
    }
}

/// The default rule, with the player's arrows taking precedence.
pub struct WithArrows<'a>(pub &'a Arrows);

impl Direction for WithArrows<'_> {
    fn source_is_first(&self, a: BlockPos, b: BlockPos, ac: bool, bc: bool) -> bool {
        ContainerFirst.source_is_first(a, b, ac, bc)
    }

    fn arrow(&self, cell: BlockPos) -> Option<BlockPos> {
        self.0.get(cell)
    }
}
