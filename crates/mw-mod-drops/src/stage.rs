//! 暂存差量：生成按序追加，取走按编号写“剩余件数”的绝对值。

use crate::wire::{floats, key, len, Reader};
use mw_runtime::action::{ResKey, Stage};
use std::collections::BTreeMap;

const VERSION: u8 = 1;

/// 一次生成或撒落。
#[derive(Clone, Debug, PartialEq)]
pub struct Spawned {
    /// 位置，米。
    pub pos: [f32; 3],
    /// 初速，撒落时忽略。
    pub vel: [f32; 3],
    /// 物品键。
    pub key: ResKey,
    /// 总件数。
    pub count: u32,
    /// 拾取冷却，毫秒。
    pub delay_ms: u32,
    /// 是否撒落。
    pub scatter: bool,
    /// 产生的堆数，用于容量核对。
    pub piles: u32,
}

/// 掉落物域暂存差量，可编码。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropsStage {
    pub(crate) spawns: Vec<Spawned>,
    pub(crate) remain: BTreeMap<u64, u32>,
}

impl DropsStage {
    /// 本差量里的生成，按发生顺序。
    pub fn spawns(&self) -> &[Spawned] {
        &self.spawns
    }

    /// 被取走后的剩余件数，按编号升序；0 表示取空移除。
    pub fn remaining(&self) -> impl Iterator<Item = (u64, u32)> + '_ {
        self.remain.iter().map(|(id, n)| (*id, *n))
    }

    /// 某一堆在本差量里的剩余件数。
    pub fn remaining_of(&self, id: u64) -> Option<u32> {
        self.remain.get(&id).copied()
    }

    /// 本差量将占用的堆数。
    pub fn piles(&self) -> u32 {
        self.spawns.iter().map(|s| s.piles).sum()
    }

    #[doc(hidden)]
    pub fn set_remaining_for_test(&mut self, id: u64, left: u32) {
        self.remain.insert(id, left);
    }

    pub(crate) fn set_remaining(&mut self, id: u64, left: u32) {
        self.remain.insert(id, left);
    }

    pub(crate) fn push(&mut self, s: Spawned) {
        self.spawns.push(s);
    }
}

fn encode_into(stage: &DropsStage, out: &mut Vec<u8>) -> Result<(), String> {
    out.push(VERSION);
    out.extend(len(stage.spawns.len())?);
    for s in &stage.spawns {
        floats(out, &s.pos);
        floats(out, &s.vel);
        key(out, &s.key)?;
        out.extend(s.count.to_le_bytes());
        out.extend(s.delay_ms.to_le_bytes());
        out.push(u8::from(s.scatter));
        out.extend(s.piles.to_le_bytes());
    }
    out.extend(len(stage.remain.len())?);
    for (id, left) in &stage.remain {
        out.extend(id.to_le_bytes());
        out.extend(left.to_le_bytes());
    }
    Ok(())
}

impl Stage for DropsStage {
    fn is_empty(&self) -> bool {
        self.spawns.is_empty() && self.remain.is_empty()
    }

    /// 编码。差量来自已核对的计划，不会超限；超限视为程序错误。
    fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        encode_into(self, &mut out).expect("暂存差量的长度均在核对时限定");
        out
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader(bytes);
        if r.u8()? != VERSION {
            return Err("不支持的暂存差量版本".into());
        }
        let mut stage = Self::default();
        let n = r.u32()? as usize;
        if n > r.0.len() / 30 {
            return Err("生成条数超出剩余长度".into());
        }
        for _ in 0..n {
            let (pos, vel) = (r.vec3()?, r.vec3()?);
            let key = r.key()?;
            let (count, delay_ms) = (r.u32()?, r.u32()?);
            let scatter = match r.u8()? {
                0 => false,
                1 => true,
                t => return Err(format!("非法撒落标记 {t}")),
            };
            let piles = r.u32()?;
            if count == 0 || piles == 0 || piles > count {
                return Err("生成件数或堆数不合理".into());
            }
            stage.spawns.push(Spawned {
                pos,
                vel,
                key,
                count,
                delay_ms,
                scatter,
                piles,
            });
        }
        let m = r.u32()? as usize;
        if m > r.0.len() / 12 {
            return Err("取走条数超出剩余长度".into());
        }
        for _ in 0..m {
            let (id, left) = (r.u64()?, r.u32()?);
            if stage.remain.insert(id, left).is_some() {
                return Err(format!("重复的掉落物编号 {id}"));
            }
        }
        r.finish()?;
        Ok(stage)
    }
}
