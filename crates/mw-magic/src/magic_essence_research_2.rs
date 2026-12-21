//! 谐质与研究（下）：谐场勘测仪读数、共振晶的注谐清单与稳定度、研究项解锁集合。
//!
//! 整数运算、只用游戏时间；数值来自登记册说明列，标“提议”的在分片里标 `provisional`。

use crate::essence::{Essence, Spectrum};
use crate::field::Zone;
use crate::infusion::{stability, Infusion, Stability, MAX_SIDE};
use std::collections::BTreeSet;

/// 勘测仪覆盖的区数：所在区加相邻 8 区。
pub const SURVEY_ZONES: usize = 9;
/// 勘测仪每次读数耗能：不耗能（提议）。
pub const SURVEYOR_ENERGY: u64 = 0;
/// 共振晶注谐要求的稳定度（提议）。
pub const CRYSTAL_STABILITY: i32 = 50;
/// 共振晶清单里韧的量（提议）。
pub const CRYSTAL_TOUGH: u32 = 10;
/// 共振晶清单里铸的量（提议）。
pub const CRYSTAL_CAST: u32 = 10;

/// 勘测仪显示的一个区：当前值、上限与每秒恢复。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZoneReading {
    /// 当前值。
    pub cur: u64,
    /// 上限。
    pub cap: u64,
    /// 每秒恢复。
    pub regen_per_s: u64,
}

/// 读取所在区与相邻 8 区。下标 4 是所在区，其余按行排列（0 至 8，左上到右下）；
/// 没有谐场的区（世界边缘）为 `None`。
pub fn survey(zones: &[Option<&Zone>; SURVEY_ZONES]) -> [Option<ZoneReading>; SURVEY_ZONES] {
    zones.map(|z| {
        z.map(|z| ZoneReading {
            cur: z.cur,
            cap: z.cap,
            regen_per_s: z.regen_per_s,
        })
    })
}

/// 共振晶的注谐清单：韧 10、铸 10。
pub fn crystal_need() -> Spectrum {
    Spectrum::new(&[
        (Essence::Tough, CRYSTAL_TOUGH),
        (Essence::Cast, CRYSTAL_CAST),
    ])
}

/// 按共振晶要求的稳定度核对一组副底座布局。
pub fn crystal_stability(side: &[Option<&str>; MAX_SIDE]) -> Stability {
    stability(side, CRYSTAL_STABILITY)
}

/// 开始一次共振晶注谐：稳定度不够时返回缺口、不创建进度。
pub fn start_crystal(side: &[Option<&str>; MAX_SIDE]) -> Result<Infusion, Stability> {
    let st = crystal_stability(side);
    if st.ok() {
        Ok(Infusion::new(crystal_need()))
    } else {
        Err(st)
    }
}

/// 团队已解锁的研究项集合；解锁后机器与物品的可用性由接线按集合判断。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Unlocks {
    done: BTreeSet<String>,
}

impl Unlocks {
    /// 标记研究项已解锁，首次解锁返回 `true`。
    pub fn grant(&mut self, research: &str) -> bool {
        self.done.insert(research.to_string())
    }

    /// 研究项是否已解锁。
    pub fn has(&self, research: &str) -> bool {
        self.done.contains(research)
    }

    /// 一个对象需要的研究项里尚未解锁的，按字典序。空表示可用。
    pub fn missing<'a>(&self, requires: &[&'a str]) -> Vec<&'a str> {
        let mut m: Vec<&str> = requires.iter().copied().filter(|r| !self.has(r)).collect();
        m.sort_unstable();
        m.dedup();
        m
    }
}
