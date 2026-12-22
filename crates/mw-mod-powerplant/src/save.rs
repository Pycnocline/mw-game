//! 设备的存档：按控制器位置记种类、推进到的游戏时间、各发电口的缓冲和设备自己的状态字节。
//! 读档时设备先放在待接手表里，控制器所在的结构成形后才接手，所以区块晚到也不丢。

use crate::kind::Kind;
use crate::site::{PowerPlantSite, Saved};
use mw_machine::Factory;
use mw_world::BlockPos;

const VERSION: u8 = 1;

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        if self.0.len() < n {
            return Err("设备存档被截断".into());
        }
        let (head, tail) = self.0.split_at(n);
        self.0 = tail;
        Ok(head)
    }

    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().expect("四字节"),
        ))
    }

    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().expect("八字节"),
        ))
    }
}

impl PowerPlantSite {
    /// 全部设备的存档字节，含还没等到结构成形的待接手设备。
    pub fn save(&self, factory: &Factory) -> Vec<u8> {
        let rows = self.plants.rows.read().unwrap_or_else(|e| e.into_inner());
        let mut out = vec![VERSION];
        let total = rows.len() + self.pending.len();
        out.extend((total as u32).to_le_bytes());
        let mut put = |pos: BlockPos, kind: Kind, last_ms: u64, buffered: &[u64], bytes: &[u8]| {
            for v in [pos.x, pos.y, pos.z] {
                out.extend(v.to_le_bytes());
            }
            out.push(kind.tag());
            out.extend(last_ms.to_le_bytes());
            out.push(buffered.len() as u8);
            for b in buffered {
                out.extend(b.to_le_bytes());
            }
            out.extend((bytes.len() as u32).to_le_bytes());
            out.extend(bytes);
        };
        for (&pos, p) in rows.iter() {
            let buffered: Vec<u64> = p
                .outlets
                .iter()
                .map(|o| {
                    o.index
                        .filter(|_| !p.kind.is_load())
                        .map_or(0, |i| factory.plant.grid().fuel(i))
                })
                .collect();
            put(pos, p.kind, p.last_ms, &buffered, &p.device.save());
        }
        for (&pos, s) in &self.pending {
            if !rows.contains_key(&pos) {
                put(pos, s.kind, s.last_ms, &s.buffered, &s.bytes);
            }
        }
        out
    }

    /// 读回 [`Self::save`] 的字节，设备等结构成形后接手。
    ///
    /// 每台设备的状态带长度，读不出的那一台单独跳过（成形后按新设备接手），返回值逐台说明原因。
    /// 版本不认识、字节被截断或尾部多余时分不清记录边界，整体拒绝，站点保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<Vec<String>, String> {
        let mut r = Reader(bytes);
        if r.u8()? != VERSION {
            return Err("未知的设备存档版本".into());
        }
        let mut pending = std::collections::BTreeMap::new();
        let mut skipped = Vec::new();
        for _ in 0..r.u32()? {
            let pos = BlockPos::new(r.u32()? as i32, r.u32()? as i32, r.u32()? as i32);
            let tag = r.u8()?;
            let last_ms = r.u64()?;
            let n = usize::from(r.u8()?);
            let mut buffered = Vec::with_capacity(n);
            for _ in 0..n {
                buffered.push(r.u64()?);
            }
            let len = r.u32()? as usize;
            let state = r.take(len)?.to_vec();
            let at = format!("({}, {}, {})", pos.x, pos.y, pos.z);
            let Some(kind) = Kind::from_tag(tag) else {
                skipped.push(format!("{at}：未知的设备种类 {tag}"));
                continue;
            };
            if kind.restore(&state).is_none() {
                skipped.push(format!("{at}：{kind:?} 的状态无效"));
                continue;
            }
            if pending.contains_key(&pos) {
                skipped.push(format!("{at}：同一位置有两条记录"));
                continue;
            }
            pending.insert(
                pos,
                Saved {
                    kind,
                    bytes: state,
                    last_ms,
                    buffered,
                },
            );
        }
        if !r.0.is_empty() {
            return Err("设备存档尾部多余".into());
        }
        self.pending = pending;
        Ok(skipped)
    }
}
