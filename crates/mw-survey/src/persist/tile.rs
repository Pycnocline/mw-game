use super::{ordered, SurveySave, TILE_DOMAIN, VERSION};
use crate::Tile;
use mw_save::{Persist, Reader, Writer};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TileSave {
    pub tiles: BTreeMap<(u64, [i32; 2]), Tile>,
}

impl SurveySave {
    pub fn visible_tile<'a>(
        &self,
        tiles: &'a TileSave,
        player: u64,
        chunk: [i32; 2],
    ) -> Option<&'a Tile> {
        if !self.seen.get(&player)?.contains(chunk) {
            return None;
        }
        tiles.tiles.get(&(player, chunk))
    }
}

impl Persist for TileSave {
    fn domain(&self) -> &'static str {
        TILE_DOMAIN
    }

    fn save_state(&self) -> Vec<u8> {
        // 按玩家分组。每块只有两个 i32 坐标、256 个 i16 高度和 256 个 RGB565 颜色。
        let mut counts = BTreeMap::new();
        for (id, _) in self.tiles.keys() {
            *counts.entry(*id).or_insert(0u32) += 1;
        }
        let mut w = Writer::new();
        w.u8(VERSION).u32(counts.len() as u32);
        let mut current = None;
        for (&(id, [x, z]), tile) in &self.tiles {
            if current != Some(id) {
                w.u64(id).u32(counts[&id]);
                current = Some(id);
            }
            w.i32(x).i32(z);
            for h in tile.heights {
                let [lo, hi] = h.to_le_bytes();
                w.u8(lo).u8(hi);
            }
            for c in tile.colors {
                let [lo, hi] = c.to_le_bytes();
                w.u8(lo).u8(hi);
            }
        }
        w.finish()
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut r = Reader::new(bytes);
        if r.u8()? != VERSION {
            return Err("瓦片存档版本无效".into());
        }
        let mut tiles = BTreeMap::new();
        let mut player = None;
        for _ in 0..r.u32()? {
            let id = r.u64()?;
            ordered(&mut player, id)?;
            let n = r.u32()?;
            if n == 0 {
                return Err("空瓦片分组".into());
            }
            let mut prev = None;
            for _ in 0..n {
                let chunk = [r.i32()?, r.i32()?];
                ordered(&mut prev, chunk)?;
                let mut tile = Tile {
                    chunk,
                    heights: [0; 256],
                    colors: [0; 256],
                };
                for h in &mut tile.heights {
                    *h = i16::from_le_bytes([r.u8()?, r.u8()?]);
                }
                for c in &mut tile.colors {
                    *c = u16::from_le_bytes([r.u8()?, r.u8()?]);
                }
                tiles.insert((id, chunk), tile);
            }
        }
        if !r.is_empty() {
            return Err("瓦片存档多余字节".into());
        }
        self.tiles = tiles;
        Ok(())
    }
}
