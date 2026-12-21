//! 谐质研究（后续批）：里程碑、稳定运转计时、谐木与谐植的生长条件、谐学图鉴的条目可见性。
//!
//! 数值只取登记册说明列（均为“提议”）：谐场不低于上限 25% 才正常生长；谐木树苗约 8 分钟成熟、
//! 成树掉 1 份谐粉；谐植约 10 分钟成熟、收 2 份谐粉与 1 份对应谐质；稳定运转为连续 10 小时无失稳。
//! 全部整数，只看游戏毫秒，不依赖更新频率。

use crate::essence::Essence;
use crate::field::Zone;
use crate::magic_essence_research_2::Unlocks;
use std::collections::BTreeSet;

/// 正常生长要求的谐场占比下限（百分数）。
pub const GROW_MIN_PCT: u64 = 25;
/// 谐木树苗成熟用时（游戏毫秒）。
pub const SAPLING_MS: u64 = 8 * 60_000;
/// 谐植成熟用时（游戏毫秒）。
pub const CROP_MS: u64 = 10 * 60_000;
/// 每棵成树掉落的谐粉份数。
pub const TREE_DUST: u32 = 1;
/// 每次谐植收获的谐粉份数。
pub const CROP_DUST: u32 = 2;
/// 稳定运转需要的连续无失稳时长（游戏毫秒）：10 小时。
pub const STABLE_RUN_MS: u64 = 10 * 3_600_000;

/// 谐场当前值是否不低于上限的 25%：是则谐木、谐植正常生长。上限为 0 的区不算。
pub fn zone_grows(zone: &Zone) -> bool {
    zone.cap > 0 && zone.cur * 100 >= zone.cap * GROW_MIN_PCT
}

/// 一株生长中的谐木或谐植：只有所在区谐场够高时才累计生长时间，不够就暂停（不倒退）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Growth {
    need_ms: u64,
    grown_ms: u64,
}

impl Growth {
    /// 新种下的谐木树苗。
    pub fn sapling() -> Self {
        Self::with_need(SAPLING_MS)
    }

    /// 新种下的谐植种子。
    pub fn crop() -> Self {
        Self::with_need(CROP_MS)
    }

    fn with_need(need_ms: u64) -> Self {
        Self {
            need_ms,
            grown_ms: 0,
        }
    }

    /// 经过 `dt_ms` 毫秒；`zone_ok` 来自 [`zone_grows`]。返回是否已成熟。
    pub fn step(&mut self, dt_ms: u64, zone_ok: bool) -> bool {
        if zone_ok {
            self.grown_ms = (self.grown_ms + dt_ms).min(self.need_ms);
        }
        self.mature()
    }

    /// 是否已成熟。
    pub fn mature(&self) -> bool {
        self.grown_ms >= self.need_ms
    }
}

/// 谐植种子的四种类型，对应四基谐。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seed {
    /// 刚。
    Rigid,
    /// 流。
    Flow,
    /// 炽。
    Blaze,
    /// 蚀。
    Decay,
}

impl Seed {
    /// 收获得到的谐质：刚、流、炽、蚀各 1 份。
    pub fn essence(self) -> Essence {
        match self {
            Seed::Rigid => Essence::Rigid,
            Seed::Flow => Essence::Flow,
            Seed::Blaze => Essence::Heat,
            Seed::Decay => Essence::Decay,
        }
    }
}

/// 成熟谐植的收获：谐粉份数、对应谐质与份数。未成熟返回 `None`。
pub fn harvest(growth: &Growth, seed: Seed) -> Option<(u32, Essence, u32)> {
    growth.mature().then(|| (CROP_DUST, seed.essence(), 1))
}

/// 成熟谐木树的掉落谐粉份数；未成熟为 0。
pub fn tree_drop(growth: &Growth) -> u32 {
    if growth.mature() {
        TREE_DUST
    } else {
        0
    }
}

/// 触发里程碑的事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// 首次析出谐谱。
    Extracted,
    /// 完成一件注谐产物。
    Infused,
    /// 装配出一根谐导棒。
    WandAssembled,
    /// 谐质并入存储网络并完成一单。
    NetworkOrderDone,
    /// 放置谐场核。
    FieldCorePlaced,
    /// 完成一次生质灌注。
    AltarInfused,
    /// 完成一场仪式。
    RitualDone,
}

impl Event {
    /// 事件对应的里程碑标识。
    pub fn milestone(self) -> &'static str {
        match self {
            Event::Extracted => "base:milestone_first_extract",
            Event::Infused => "base:milestone_first_infuse",
            Event::WandAssembled => "base:milestone_first_wand",
            Event::NetworkOrderDone => "base:milestone_network",
            Event::FieldCorePlaced => "base:milestone_field_core",
            Event::AltarInfused => "base:milestone_altar",
            Event::RitualDone => "base:milestone_ritual",
        }
    }
}

/// 团队已达成的里程碑；每个只在第一次触发时算数。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Milestones {
    done: BTreeSet<&'static str>,
}

impl Milestones {
    /// 记录事件，首次达成返回里程碑标识，重复返回 `None`。
    pub fn record(&mut self, e: Event) -> Option<&'static str> {
        let id = e.milestone();
        self.done.insert(id).then_some(id)
    }

    /// 里程碑是否已达成。
    pub fn has(&self, id: &str) -> bool {
        self.done.contains(id)
    }
}

/// 一座注谐台的稳定运转计时：连续 10 小时失稳计数为 0 才算稳定运转。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StableRun {
    run_ms: u64,
    reached: bool,
}

impl StableRun {
    /// 经过 `dt_ms` 毫秒，`instability` 为当前失稳计数。出现失稳则连续时长清零；
    /// 首次满 10 小时返回 `true`，之后里程碑已达成，不再重复。
    pub fn step(&mut self, dt_ms: u64, instability: u32) -> bool {
        if instability > 0 {
            self.run_ms = 0;
            return false;
        }
        self.run_ms = (self.run_ms + dt_ms).min(STABLE_RUN_MS);
        let first = self.run_ms >= STABLE_RUN_MS && !self.reached;
        self.reached |= first;
        first
    }

    /// 已连续无失稳的毫秒数。
    pub fn run_ms(&self) -> u64 {
        self.run_ms
    }
}

/// 谐学图鉴的一个条目及其显示条件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuideEntry {
    /// 条目标识。
    pub id: String,
    /// 需要已解锁的研究项，没有则不限。
    pub research: Option<String>,
    /// 需要已登记的样本，没有则不限。
    pub sample: Option<String>,
}

/// 图鉴条目的显示状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuideState {
    /// 条件齐备，显示全文与教程。
    Open,
    /// 缺项，显示缺口提示：缺的研究项与缺的样本。
    Locked {
        /// 缺的研究项。
        research: Option<String>,
        /// 缺的样本。
        sample: Option<String>,
    },
}

/// 按已解锁研究与已登记样本给出每个条目的显示状态，顺序同输入。
pub fn guide_view(
    entries: &[GuideEntry],
    unlocks: &Unlocks,
    samples: &BTreeSet<String>,
) -> Vec<(String, GuideState)> {
    entries
        .iter()
        .map(|e| {
            let research = e.research.clone().filter(|r| !unlocks.has(r));
            let sample = e.sample.clone().filter(|s| !samples.contains(s));
            let st = if research.is_none() && sample.is_none() {
                GuideState::Open
            } else {
                GuideState::Locked { research, sample }
            };
            (e.id.clone(), st)
        })
        .collect()
}
