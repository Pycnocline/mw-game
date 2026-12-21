//! 终局后续奖励：终局手册（预览计算器与停机原因表）、五枚挑战奖杯与六族图鉴印章。
//!
//! 奖杯不提供属性，只记录“一次挑战是否达成”；计算器只读本包已有类型的常量，整数、无时钟。

use crate::archive::{CoreMade, Material};
use crate::catalyst::{Blocked as CatalystBlocked, Mode};
use crate::resolver::{Blocked as ResolverBlocked, Rings, RETURN_FLUID_ML, WORKING_FLUID_ML};
use crate::star_forge::Blocked as ForgeBlocked;
use crate::vault_tower::Tower;
use crate::Key;
use std::collections::BTreeSet;

/// 手册的三类页，随研究逐页解锁。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Page {
    /// 五座结构的可投影结构图。
    Structures,
    /// 本批预览计算器。
    Calculator,
    /// 常见停机原因对照表。
    StopReasons,
}

/// 终局手册：记录已解锁的页。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manual {
    unlocked: BTreeSet<Page>,
}

impl Manual {
    /// 解锁一页，已解锁返回 `false`。
    pub fn unlock(&mut self, page: Page) -> bool {
        self.unlocked.insert(page)
    }

    /// 该页能否阅读。
    pub fn can_read(&self, page: Page) -> bool {
        self.unlocked.contains(&page)
    }
}

/// 解析炉的批预览：输入环级得出功率、时长与耗量。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolverPreview {
    /// 运行功率，每秒单位数。
    pub power_per_s: u64,
    /// 单批时长，毫秒。
    pub batch_ms: u32,
    /// `batches` 批的总耗时，毫秒。
    pub total_ms: u64,
    /// `batches` 批的总耗能，单位。
    pub energy: u64,
    /// `batches` 批的工质耗量，毫升。
    pub working_ml: u64,
    /// `batches` 批完工后返还的高温工质，毫升。
    pub return_ml: u64,
}

/// 计算连续 `batches` 批解析的预览。
pub fn resolver_preview(rings: Rings, batches: u32) -> ResolverPreview {
    let n = batches as u64;
    ResolverPreview {
        power_per_s: rings.power_per_s(),
        batch_ms: rings.batch_ms(),
        total_ms: rings.batch_ms() as u64 * n,
        energy: rings.batch_energy() * n,
        working_ml: WORKING_FLUID_ML * n,
        return_ml: RETURN_FLUID_ML * n,
    }
}

/// 恒星熔炉每分钟耗燃料，千分之一份：`k² × (100 − 节约%) × 100`。燃烧档 2、无节约为 40,000（即 40 份）。
pub fn fuel_per_minute_milli(level: u8, saving_pct: u32) -> u64 {
    let k = level as u64;
    k * k * (100 - saving_pct.min(100)) as u64 * 100
}

/// 催化熔炉 `batches` 批的预览：（催化液耗量，残液产出，净损耗），毫升。
pub fn catalyst_preview(mode: Mode, batches: u32) -> (u64, u64, u64) {
    let n = batches as u64;
    (
        mode.cost_ml() * n,
        mode.residue_ml() * n,
        mode.net_loss_ml() * n,
    )
}

/// 解析炉停机原因对照键，界面按键取文案。
pub fn resolver_reason(b: &ResolverBlocked) -> &'static str {
    match b {
        ResolverBlocked::LevelTooLow { .. } => "resolver.level_too_low",
        ResolverBlocked::Samples { .. } => "resolver.samples",
        ResolverBlocked::WorkingFluid { .. } => "resolver.working_fluid",
        ResolverBlocked::OutputSpace { .. } => "resolver.output_space",
        ResolverBlocked::Busy => "resolver.busy",
    }
}

/// 恒星熔炉停机原因对照键。
pub fn forge_reason(b: &ForgeBlocked) -> &'static str {
    match b {
        ForgeBlocked::Unlit => "star_forge.unlit",
        ForgeBlocked::NeedLevel(_) => "star_forge.need_level",
        ForgeBlocked::Cold { .. } => "star_forge.cold",
    }
}

/// 催化熔炉停机原因对照键。
pub fn catalyst_reason(b: &CatalystBlocked) -> &'static str {
    match b {
        CatalystBlocked::Catalyst { .. } => "catalyst.catalyst",
        CatalystBlocked::ResidueSpace { .. } => "catalyst.residue_space",
    }
}

/// 连续计数型挑战：连续命中达到目标即完成，中断归零。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Streak {
    target: u32,
    run: u32,
}

impl Streak {
    /// 目标连续次数。
    pub fn new(target: u32) -> Self {
        Self { target, run: 0 }
    }

    /// 命中一次。
    pub fn hit(&mut self) {
        self.run = self.run.saturating_add(1);
    }

    /// 中断，计数归零（已完成的挑战由调用方保留成绩，不再调用）。
    pub fn reset(&mut self) {
        self.run = 0;
    }

    /// 当前连续次数。
    pub fn run(&self) -> u32 {
        self.run
    }

    /// 是否已达目标。
    pub fn done(&self) -> bool {
        self.run >= self.target
    }
}

/// “零新增催化液”挑战要求的连续批数。
pub const ZERO_WASTE_BATCHES: u32 = 20;
/// “稳定解析”挑战要求的连续批数。
pub const STEADY_BATCHES: u32 = 10;
/// “低档冶炼”挑战允许的最高燃烧档。
pub const LOW_BURN_MAX_LEVEL: u8 = 2;
/// 致密核图鉴的总颗数。
pub const ATLAS_CORES: usize = 13;
/// 图鉴材料族按序号排列的键，`Material::family` 取这里的下标。
pub const FAMILIES: [&str; 6] = [
    "base_metal",
    "rare_metal",
    "crystal",
    "mineral",
    "polymer",
    "energy",
];

/// 零新增催化液：每完工一批调用一次，当批若调配过新催化液则中断。
pub fn zero_waste_batch(s: &mut Streak, brewed_new: bool) {
    if brewed_new {
        s.reset();
    } else {
        s.hit();
    }
}

/// 稳定解析：每完工一批命中一次，任何停机（缺口或断电）中断。
pub fn steady_resolve(s: &mut Streak, batch_done: bool, stopped: bool) {
    if stopped {
        s.reset();
    } else if batch_done {
        s.hit();
    }
}

/// 低档冶炼：全程燃烧档不超过 2 完成一块星熔合金锭。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LowBurn {
    max_level: u8,
    done: bool,
}

impl LowBurn {
    /// 记录某一刻的燃烧档（点火与换档时调用）。
    pub fn note_level(&mut self, level: u8) {
        self.max_level = self.max_level.max(level);
    }

    /// 出了一块星熔合金锭；全程不超过 2 档则达成。
    pub fn ingot_made(&mut self) -> bool {
        if self.max_level <= LOW_BURN_MAX_LEVEL {
            self.done = true;
        }
        self.done
    }

    /// 放弃本次尝试，重新计档。
    pub fn restart(&mut self) {
        *self = Self::default();
    }

    /// 是否已达成。
    pub fn done(&self) -> bool {
        self.done
    }
}

/// 塔满：8 层同时存满。
pub fn tower_full_8(t: &Tower) -> bool {
    t.layers() == crate::vault_tower::MAX_LAYERS && t.stored_milli() == t.capacity() * 1000
}

/// 图鉴点亮记录：按材料记已点亮的致密核，按族发印章。
#[derive(Clone, Debug)]
pub struct Lit {
    materials: Vec<Material>,
    lit: BTreeSet<Key>,
    stamped: BTreeSet<u16>,
}

impl Lit {
    /// 以全部材料（含族）建立记录。
    pub fn new(materials: Vec<Material>) -> Self {
        Self {
            materials,
            lit: BTreeSet::new(),
            stamped: BTreeSet::new(),
        }
    }

    /// 一颗致密核产出：点亮该材料，返回本次新集齐的族号（每族只返回一次）。
    pub fn observe(&mut self, made: &CoreMade) -> Vec<u16> {
        if self.materials.iter().any(|m| m.key == made.material) {
            self.lit.insert(made.material);
        }
        let mut fresh = Vec::new();
        for f in self
            .materials
            .iter()
            .map(|m| m.family)
            .collect::<BTreeSet<_>>()
        {
            let all = self
                .materials
                .iter()
                .filter(|m| m.family == f)
                .all(|m| self.lit.contains(&m.key));
            if all && self.stamped.insert(f) {
                fresh.push(f);
            }
        }
        fresh
    }

    /// 已点亮的致密核数。
    pub fn lit_count(&self) -> usize {
        self.lit.len()
    }

    /// 13 颗全部点亮。
    pub fn full_atlas(&self) -> bool {
        self.lit.len() >= ATLAS_CORES
    }
}

/// 族印章的物品标识，族号超出六族返回 `None`。
pub fn stamp_id(family: u16) -> Option<String> {
    FAMILIES
        .get(family as usize)
        .map(|k| format!("base:dense_atlas_stamp_{k}"))
}
