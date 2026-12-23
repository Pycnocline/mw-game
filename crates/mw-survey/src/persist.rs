//! 只在整个域通过校验后替换原状态。各集合按稳定键升序写入。
//! 勘探域只保存 `layers`（位 0）与 `seen`（位 2）；个人路标位（位 1）被显式拒绝。
mod layer;

use crate::{Layer, Seen};
use mw_save::{Persist, Reader, Writer};
use std::collections::{BTreeMap, BTreeSet};

pub const DOMAIN: &str = "survey";
const VERSION: u8 = 1;
const FLAG_LAYER: u8 = 1;
const FLAG_LEGACY_BOOK: u8 = 2;
const FLAG_SEEN: u8 = 4;

fn write_pos(w: &mut Writer, pos: [i64; 3]) {
    for v in pos {
        w.u64(v as u64);
    }
}
fn read_pos(r: &mut Reader<'_>) -> Result<[i64; 3], String> {
    Ok([r.u64()? as i64, r.u64()? as i64, r.u64()? as i64])
}
fn ordered<T: Ord + Copy>(prev: &mut Option<T>, current: T) -> Result<(), String> {
    if prev.is_some_and(|v| v >= current) {
        return Err("存档键重复或未升序排列".into());
    }
    *prev = Some(current);
    Ok(())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SurveySave {
    pub layers: BTreeMap<u64, Layer>,
    pub seen: BTreeMap<u64, Seen>,
}

impl Persist for SurveySave {
    fn domain(&self) -> &'static str {
        DOMAIN
    }
    fn save_state(&self) -> Vec<u8> {
        let players: BTreeSet<_> = self.layers.keys().chain(self.seen.keys()).collect();
        let mut w = Writer::new();
        w.u8(VERSION).u32(players.len() as u32);
        for &id in players {
            let (layer, seen) = (self.layers.get(&id), self.seen.get(&id));
            let flags = (if layer.is_some() { FLAG_LAYER } else { 0 })
                | (if seen.is_some() { FLAG_SEEN } else { 0 });
            w.u64(id).u8(flags);
            if let Some(layer) = layer {
                layer.write_to(&mut w);
            }
            if let Some(seen) = seen {
                w.u32(seen.len() as u32);
                for &[x, z] in &seen.0 {
                    w.coord(x).coord(z);
                }
            }
        }
        w.finish()
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut r = Reader::new(bytes);
        if r.u8()? != VERSION {
            return Err("勘测存档版本无效".into());
        }
        let mut loaded = Self::default();
        let mut prev = None;
        for _ in 0..r.u32()? {
            let id = r.u64()?;
            ordered(&mut prev, id)?;
            let flags = r.u8()?;
            if flags & FLAG_LEGACY_BOOK != 0 {
                return Err("勘探域不包含个人路标，请由地图维护".into());
            }
            if flags == 0 || (flags & !(FLAG_LAYER | FLAG_SEEN)) != 0 {
                return Err("玩家勘测数据标志无效".into());
            }
            if flags & FLAG_LAYER != 0 {
                loaded.layers.insert(id, Layer::read_from(&mut r)?);
            }
            if flags & FLAG_SEEN != 0 {
                let mut seen = Seen::default();
                let mut prev = None;
                for _ in 0..r.u32()? {
                    let c = [r.coord()?, r.coord()?];
                    ordered(&mut prev, c)?;
                    seen.0.insert(c);
                }
                loaded.seen.insert(id, seen);
            }
        }
        if !r.is_empty() {
            return Err("勘测存档多余字节".into());
        }
        *self = loaded;
        Ok(())
    }
}
