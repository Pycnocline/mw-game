//! 冶炼炉物料状态的存档：独立的一个域，旧存档没有这个域时按“没有在制货物”读入。
//!
//! 格式：版本字节 1，条数，每条为位置、待交批数、目标炉温、在制矿种序列、退矿表、待放热锭表。
//! 矿种用 `SMELT_ORES` 的下标，不存物品编号。
use super::smelter_io::Io;
use super::*;
use mw_runtime::{Reader, Writer};

const VERSION: u8 = 1;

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
        }
        w.finish()
    }

    /// 读回物料状态。必须在 [`Self::load`] 之后、`bind_items` 之后调用；炉子不在或批数对不上就整体拒绝。
    pub fn load_io(&mut self, bytes: &[u8]) -> Result<(), String> {
        let kinds = self.ores.len();
        let mut r = Reader::new(bytes);
        if r.u8()? != VERSION {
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
            staged.push((
                pos,
                want,
                deg,
                queue,
                get_map(&mut r, kinds)?,
                get_map(&mut r, kinds)?,
            ));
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
        for (pos, want, deg, queue, back, held) in staged {
            let h = rows.get_mut(&pos).ok_or("物料存档的炉不存在")?;
            h.io.ores = self.ores.clone();
            h.io.credited = h.furnace.delivered();
            (h.io.want, h.io.deg, h.io.queue) = (want, deg, queue);
            (h.io.back, h.io.held) = (back, held);
        }
        Ok(())
    }
}
