//! 瓦片只保存顶层可见面的颜色与高度。没有读完所有列前不返回摘要。
use mw_world::{BlockAccess, BlockId, BlockPos, CHUNK_SIZE};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tile {
    pub chunk: [i32; 2],
    pub heights: [i16; 256],
    pub colors: [u16; 256],
}

pub fn summarize(
    w: &dyn BlockAccess,
    chunk: [i32; 2],
    y_top: i32,
    y_bottom: i32,
    color: &dyn Fn(BlockId) -> Option<u16>,
) -> Option<Tile> {
    if y_top < y_bottom {
        return None;
    }
    let x0 = chunk[0].checked_mul(CHUNK_SIZE)?;
    let z0 = chunk[1].checked_mul(CHUNK_SIZE)?;
    let mut tile = Tile {
        chunk,
        heights: [0; 256],
        colors: [0; 256],
    };
    for z in 0..CHUNK_SIZE {
        for x in 0..CHUNK_SIZE {
            let index = (z * CHUNK_SIZE + x) as usize;
            let mut top = None;
            for y in (y_bottom..=y_top).rev() {
                let block = w.block(BlockPos::new(x0 + x, y, z0 + z))?;
                if let Some(rgb) = color(block) {
                    tile.colors[index] = rgb;
                    top = Some(y);
                    break;
                }
            }
            tile.heights[index] = i16::try_from(top.or_else(|| y_bottom.checked_sub(1))?).ok()?;
        }
    }
    Some(tile)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen(pub(crate) BTreeSet<[i32; 2]>);
impl Seen {
    pub fn mark_around(&mut self, chunk: [i32; 2], radius: i32) {
        if radius < 0 {
            return;
        }
        let range = |c: i32| c.saturating_sub(radius)..=c.saturating_add(radius);
        for x in range(chunk[0]) {
            for z in range(chunk[1]) {
                self.0.insert([x, z]);
            }
        }
    }
    pub fn contains(&self, c: [i32; 2]) -> bool {
        self.0.contains(&c)
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
