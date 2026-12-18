//! 致密压缩、致密核图鉴与微粒收集器（终局 05）。
//!
//! 压缩机每 10 毫秒最多吸收 1 份材料（每秒 100 份），多种材料同时到达时按材料表顺序
//! 轮流吸收。每种材料单独记进度，切换输入不清零。轮转位置与当前时段已走的毫秒数
//! 一起存档，读档不会重发已产出的致密核。

use crate::Key;
use std::collections::BTreeMap;

/// 每份吸收所占的毫秒数。
pub const SLOT_MS: u32 = 10;
/// 微粒收集器每份的毫秒数。
pub const PARTICLE_MS: u64 = 300_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Material {
    pub key: Key,
    /// 压成一颗致密核所需份数。
    pub target: u64,
    /// 所属材料族，图鉴按族点亮。
    pub family: u16,
}

/// 一颗致密核产出的时刻与来源。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoreMade {
    pub material: Key,
    pub at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct CompressorSaved {
    pub progress: Vec<u64>,
    /// 下一个先尝试的材料序号。
    pub cursor: usize,
    /// 当前 10 毫秒时段已走的毫秒数。
    pub slot_ms: u32,
    pub clock_ms: u64,
}

#[derive(Clone, Debug)]
pub struct Compressor {
    materials: Vec<Material>,
    s: CompressorSaved,
}

impl Compressor {
    pub fn new(materials: Vec<Material>) -> Self {
        let n = materials.len();
        Self {
            materials,
            s: CompressorSaved {
                progress: vec![0; n],
                ..Default::default()
            },
        }
    }

    pub fn progress(&self, index: usize) -> u64 {
        self.s.progress[index]
    }

    pub fn clock_ms(&self) -> u64 {
        self.s.clock_ms
    }

    /// 推进 `dt_ms` 毫秒。每个满 10 毫秒的时段末，`take(i)` 被依次调用，返回真表示材料
    /// `i` 此刻有 1 份可吸收并已由调用方扣除；第一个返回真的材料被吸收，轮转位置移到它后面。
    pub fn advance(&mut self, dt_ms: u64, mut take: impl FnMut(usize) -> bool) -> Vec<CoreMade> {
        let mut made = Vec::new();
        let n = self.materials.len();
        let mut left = dt_ms;
        while left > 0 {
            let need = (SLOT_MS - self.s.slot_ms) as u64;
            if left < need {
                self.s.slot_ms += left as u32;
                self.s.clock_ms += left;
                break;
            }
            left -= need;
            self.s.clock_ms += need;
            self.s.slot_ms = 0;
            for off in 0..n {
                let i = (self.s.cursor + off) % n;
                if take(i) {
                    self.s.cursor = (i + 1) % n;
                    self.s.progress[i] += 1;
                    if self.s.progress[i] >= self.materials[i].target {
                        self.s.progress[i] -= self.materials[i].target;
                        made.push(CoreMade {
                            material: self.materials[i].key,
                            at_ms: self.s.clock_ms,
                        });
                    }
                    break;
                }
            }
        }
        made
    }

    pub fn save(&self) -> CompressorSaved {
        self.s.clone()
    }

    /// 读档。材料数不符时拒绝。
    pub fn load(&mut self, s: CompressorSaved) -> bool {
        if s.progress.len() != self.materials.len() {
            return false;
        }
        self.s = s;
        true
    }
}

/// 订单缺什么，直接显示。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Missing {
    /// 缺这些材料族的致密核，各缺 1 颗。
    Families(Vec<u16>),
}

/// 致密核图鉴：每族已获得的致密核数。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Atlas {
    cores: BTreeMap<u16, u64>,
    families: Vec<u16>,
}

impl Atlas {
    pub fn new(families: Vec<u16>) -> Self {
        Self {
            cores: BTreeMap::new(),
            families,
        }
    }

    pub fn add(&mut self, family: u16) {
        *self.cores.entry(family).or_default() += 1;
    }

    pub fn count(&self, family: u16) -> u64 {
        self.cores.get(&family).copied().unwrap_or(0)
    }

    pub fn lit(&self, family: u16) -> bool {
        self.count(family) > 0
    }

    /// 原初合金要求每族至少 1 颗致密核。
    pub fn alloy_check(&self) -> Result<(), Missing> {
        let miss: Vec<u16> = self
            .families
            .iter()
            .copied()
            .filter(|&f| !self.lit(f))
            .collect();
        if miss.is_empty() {
            Ok(())
        } else {
            Err(Missing::Families(miss))
        }
    }
}

/// 微粒收集器阵列：并行等于收集单元数，断电时进度暂停并保留。
#[derive(Clone, Debug, Default)]
pub struct Collector {
    pub units: u32,
    /// 已累计的“单元·毫秒”，满 [`PARTICLE_MS`] 产出 1 份。
    progress: u64,
}

impl Collector {
    pub fn new(units: u32) -> Self {
        Self { units, progress: 0 }
    }

    pub fn progress_ms(&self) -> u64 {
        self.progress
    }

    /// 推进 `dt_ms` 毫秒，返回产出的份数。每多一个单元，进度快一倍速。
    pub fn advance(&mut self, dt_ms: u64, powered: bool) -> u64 {
        if !powered {
            return 0;
        }
        self.progress += dt_ms * self.units as u64;
        let n = self.progress / PARTICLE_MS;
        self.progress %= PARTICLE_MS;
        n
    }

    pub fn save(&self) -> u64 {
        self.progress
    }

    pub fn load(&mut self, progress: u64) {
        self.progress = progress;
    }
}
