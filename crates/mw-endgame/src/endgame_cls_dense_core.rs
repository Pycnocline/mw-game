//! 致密核组：六个材料族、单颗致密核的目标与解封返还、按材料的图鉴点亮（#634）。
//!
//! 压缩与轮转吸收仍由 [`crate::archive::Compressor`] 负责；本模块给出族的划分、
//! 把“材料键、目标、族”装配成压缩机材料表的辅助，以及按材料记录的图鉴
//! [`Collection`]（[`crate::archive::Atlas`] 只按族记数，看不出一个族里每种材料是否点亮）。
//! 全部整数运算。13 种致密核的 id 与目标数量在分片 `endgame-cls-dense-core`。

use crate::archive::{Material, SLOT_MS};
use crate::Key;
use std::collections::BTreeSet;

/// 解封一颗致密核返还目标数量的百分比（提议 B，已确认取舍 35）。
pub const UNSEAL_REFUND_PERCENT: u64 = 50;

/// 六个材料族。编号 1 到 6，与 [`crate::archive::Atlas`] 的族编号一致。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Family {
    /// 基础金属，6 颗。
    BaseMetal = 1,
    /// 稀有金属，1 颗。
    RareMetal = 2,
    /// 晶体，2 颗。
    Crystal = 3,
    /// 矿物，2 颗。
    Mineral = 4,
    /// 聚合物，1 颗。
    Polymer = 5,
    /// 能源物质，1 颗。
    Energy = 6,
}

impl Family {
    /// 六个族，按编号升序。
    pub const ALL: [Family; 6] = [
        Family::BaseMetal,
        Family::RareMetal,
        Family::Crystal,
        Family::Mineral,
        Family::Polymer,
        Family::Energy,
    ];

    /// 族编号，用作压缩机材料表与图鉴的 `family`。
    pub fn id(self) -> u16 {
        self as u16
    }

    /// 数据里的族名。
    pub fn name(self) -> &'static str {
        match self {
            Family::BaseMetal => "base_metal",
            Family::RareMetal => "rare_metal",
            Family::Crystal => "crystal",
            Family::Mineral => "mineral",
            Family::Polymer => "polymer",
            Family::Energy => "energy",
        }
    }

    /// 本族登记的致密核颗数。
    pub fn members(self) -> usize {
        match self {
            Family::BaseMetal => 6,
            Family::Crystal | Family::Mineral => 2,
            _ => 1,
        }
    }
}

/// 把（材料键，目标数量，族）装配成压缩机的材料表，顺序即轮转顺序。
pub fn materials(entries: &[(Key, u64, Family)]) -> Vec<Material> {
    entries
        .iter()
        .map(|&(key, target, family)| Material {
            key,
            target,
            family: family.id(),
        })
        .collect()
}

/// 单种材料独占压缩机时压成一颗致密核的最短毫秒数：每 10 毫秒吸收 1 份。
pub fn solo_ms(target: u64) -> u64 {
    target * SLOT_MS as u64
}

/// 解封一颗致密核返还的材料份数（提议）：目标数量的 50%，向下取整。
pub fn unseal_refund(target: u64) -> u64 {
    target * UNSEAL_REFUND_PERCENT / 100
}

/// 按材料记录的图鉴：每种致密核是否至少获得过一颗。点亮不因解封熄灭。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Collection {
    members: Vec<(Key, Family)>,
    lit: BTreeSet<Key>,
}

impl Collection {
    /// 以全部（致密核键，族）建立图鉴。
    pub fn new(members: Vec<(Key, Family)>) -> Self {
        Self {
            members,
            lit: BTreeSet::new(),
        }
    }

    /// 记录获得一颗致密核。键不在图鉴里、或已点亮时返回 `false`。
    pub fn record(&mut self, key: Key) -> bool {
        self.members.iter().any(|&(k, _)| k == key) && self.lit.insert(key)
    }

    /// 某族已点亮的颗数。
    pub fn lit_in(&self, family: Family) -> usize {
        self.members
            .iter()
            .filter(|&&(k, f)| f == family && self.lit.contains(&k))
            .count()
    }

    /// 某族是否全部点亮：该族有成员，且每颗都已点亮。
    pub fn family_complete(&self, family: Family) -> bool {
        let total = self.members.iter().filter(|&&(_, f)| f == family).count();
        total > 0 && self.lit_in(family) == total
    }

    /// 全部点亮的族，按编号升序。
    pub fn complete_families(&self) -> Vec<Family> {
        Family::ALL
            .into_iter()
            .filter(|&f| self.family_complete(f))
            .collect()
    }

    /// 图鉴是否全亮。
    pub fn all_lit(&self) -> bool {
        !self.members.is_empty() && self.lit.len() == self.members.len()
    }
}
