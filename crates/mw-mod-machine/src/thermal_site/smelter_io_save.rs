//! 冶炼炉物料状态的存档：独立的一个域，旧存档没有这个域时按“没有在制货物”读入。
//!
//! 格式：版本字节，条数，每条为位置、待交批数、目标炉温、在制矿种序列、退矿表、待放热锭表；
//! 版本 2 在每条末尾多一个待放炉渣数，版本 3 再多一个待放烟尘数。版本 1、2 仍可读入，缺的按没有处理。
//! 矿种用 `SMELT_ORES` 的下标，不存物品编号。冷却液在放行批次时就扣掉，没有在途状态要存。
use super::smelter_io::Io;
use super::*;
use mw_runtime::{Reader, Writer};

/// 当前写出的版本；读入时认 1 至 3。
const VERSION: u8 = 3;

fn put_map(w: &mut Writer, m: &BTreeMap<u8, u32>) {
    w.u32(m.len() as u32);
    for (&k, &n) in m {
        w.u8(k).u32(n);
    }
}

fn get_map(r: &mut Reader<'_>, kinds: usize) -> Result<BTreeMap<u8, u32>, String> {
    let mut out = BTreeMap::new();
    for _ in 0..r.u32()? {
        let (k, n) = (r.u8()?, r.u32()?);
        if k as usize >= kinds || n == 0 || out.insert(k, n).is_some() {
            return Err("无效的物料表".into());
        }
    }
    Ok(out)
}

impl ThermalSite {
    /// 记录每台炉的待交订单、在制批次、退矿与待放热锭。没有物料状态的炉子不写。
    pub fn save_io(&self) -> Vec<u8> {
        let rows = self.loads.0.read().unwrap_or_else(|e| e.into_inner());
        let busy: Vec<_> = rows.iter().filter(|(_, h)| !h.io.idle()).collect();
        let mut w = Writer::new();
        w.u8(VERSION).u32(busy.len() as u32);
        for (pos, h) in busy {
            let io: &Io = &h.io;
            w.u32(pos.x as u32).u32(pos.y as u32).u32(pos.z as u32);
            w.u64(io.want).u32(io.deg).u32(io.queue.len() as u32);
            io.queue.iter().for_each(|&k| {
                w.u8(k);
            });
            put_map(&mut w, &io.back);
            put_map(&mut w, &io.held);
            w.u32(io.held_slag).u32(io.held_soot);
        }
        w.finish()
    }

    /// 读回物料状态。必须在 [`Self::load`] 之后、`bind_items` 之后调用；炉子不在或批数对不上就整体拒绝。
    pub fn load_io(&mut self, bytes: &[u8]) -> Result<(), String> {
        let kinds = self.kinds.ores.len();
        let mut r = Reader::new(bytes);
        let version = r.u8()?;
        if !(1..=VERSION).contains(&version) {
            return Err("不认识的物料存档版本".into());
        }
        let mut staged = Vec::new();
        for _ in 0..r.u32()? {
            let pos = BlockPos::new(r.u32()? as i32, r.u32()? as i32, r.u32()? as i32);
            let (want, deg) = (r.u64()?, r.u32()?);
            let mut queue = std::collections::VecDeque::new();
            for _ in 0..r.u32()? {
                let k = r.u8()?;
                if k as usize >= kinds {
                    return Err("无效的矿种".into());
                }
                queue.push_back(k);
            }
            let (back, held) = (get_map(&mut r, kinds)?, get_map(&mut r, kinds)?);
            let slag = if version >= 2 { r.u32()? } else { 0 };
            if slag > 0 && self.kinds.slag.is_none() {
                return Err("物料存档有炉渣，物品表里没有炉渣".into());
            }
            let soot = if version >= 3 { r.u32()? } else { 0 };
            if soot > 0 && self.kinds.soot.is_none() {
                return Err("物料存档有烟尘，物品表里没有烟尘".into());
            }
            staged.push((pos, want, deg, queue, back, held, (slag, soot)));
        }
        if !r.is_empty() {
            return Err("物料存档存在多余字节".into());
        }
        let mut rows = self.loads.0.write().unwrap_or_else(|e| e.into_inner());
        for (pos, ..) in &staged {
            let st = rows.get(pos).ok_or("物料存档的炉不存在")?.furnace.capture();
            let q = staged.iter().find(|s| s.0 == *pos).map_or(0, |s| s.3.len());
            if q as u64 != st.runs.len() as u64 + st.left {
                return Err("在制批数与炉子对不上".into());
            }
        }
        for (pos, want, deg, queue, back, held, (slag, soot)) in staged {
            let h = rows.get_mut(&pos).ok_or("物料存档的炉不存在")?;
            h.io.kinds = self.kinds.clone();
            h.io.credited = h.furnace.delivered();
            (h.io.want, h.io.deg, h.io.queue) = (want, deg, queue);
            (h.io.back, h.io.held, h.io.held_slag) = (back, held, slag);
            h.io.held_soot = soot;
        }
        Ok(())
    }
}
