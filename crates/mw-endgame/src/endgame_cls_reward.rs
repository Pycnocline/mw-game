//! 终局奖励：五座结构的蓝图与六枚勋章。
//!
//! 蓝图只回答“投影结构时还缺哪些料”，每个结构要多少料由调用方（结构成形层）给出；勋章
//! 只在首次满足条件时发放一次，条件直接读本包已有类型的公开状态。全部整数、无时钟。

use crate::archive::Collector;
use crate::catalyst::Forge as CatalystForge;
use crate::resolver::Batch;
use crate::star_forge::{Bay, Forge as StarForge};
use crate::vault_tower::Tower;
use crate::Key;
use std::collections::BTreeSet;

/// 五座终局结构。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Structure {
    /// 天体解析炉。
    Resolver,
    /// 恒星熔炉。
    StarForge,
    /// 催化熔炉。
    CatalystForge,
    /// 分层储能塔。
    Vault,
    /// 微粒收集阵列。
    ParticleArray,
}

impl Structure {
    /// 全部结构，按设计篇 01 到 05 的顺序。
    pub const ALL: [Structure; 5] = [
        Structure::Resolver,
        Structure::StarForge,
        Structure::CatalystForge,
        Structure::Vault,
        Structure::ParticleArray,
    ];

    /// 该结构蓝图的物品标识。
    pub fn blueprint_id(self) -> &'static str {
        match self {
            Structure::Resolver => "base:blueprint_resolver",
            Structure::StarForge => "base:blueprint_star_forge",
            Structure::CatalystForge => "base:blueprint_catalyst_forge",
            Structure::Vault => "base:blueprint_vault",
            Structure::ParticleArray => "base:blueprint_particle_array",
        }
    }

    /// 该结构专属勋章。
    pub fn medal(self) -> Medal {
        match self {
            Structure::Resolver => Medal::Resolver,
            Structure::StarForge => Medal::StarForge,
            Structure::CatalystForge => Medal::CatalystForge,
            Structure::Vault => Medal::Vault,
            Structure::ParticleArray => Medal::ParticleArray,
        }
    }
}

/// 蓝图：某个结构的全部用料（物品键与数量）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blueprint {
    /// 蓝图对应的结构。
    pub structure: Structure,
    /// 整座结构需要的料，键不重复。
    pub needs: Vec<(Key, u32)>,
}

impl Blueprint {
    /// 投影时的缺料清单：`stock(key)` 给出手头数量，只列不足的，按键升序，数量为缺口。
    pub fn missing(&self, stock: impl Fn(Key) -> u32) -> Vec<(Key, u32)> {
        let mut out: Vec<(Key, u32)> = self
            .needs
            .iter()
            .filter_map(|&(k, n)| n.checked_sub(stock(k)).filter(|&m| m > 0).map(|m| (k, m)))
            .collect();
        out.sort_unstable();
        out
    }
}

/// 六枚纪念勋章，纯纪念物，不提供属性。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Medal {
    /// 终局勋章：首次完成原初合金订单。
    Primal,
    /// 解析炉勋章：首次完成一批解析。
    Resolver,
    /// 恒星熔炉勋章：首次点火并完成一批熔炼。
    StarForge,
    /// 催化熔炉勋章：首次完成一批并再生全部残液。
    CatalystForge,
    /// 储能塔勋章：首次把储能塔存满。
    Vault,
    /// 收集阵列勋章：首次产出星际微粒。
    ParticleArray,
}

impl Medal {
    /// 勋章的物品标识。
    pub fn id(self) -> &'static str {
        match self {
            Medal::Primal => "base:primal_medal",
            Medal::Resolver => "base:medal_resolver",
            Medal::StarForge => "base:medal_star_forge",
            Medal::CatalystForge => "base:medal_catalyst_forge",
            Medal::Vault => "base:medal_vault",
            Medal::ParticleArray => "base:medal_particle_array",
        }
    }
}

/// 勋章簿：每枚只发一次，可存档。每个 `observe_*` 返回本次新发放的勋章。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Medals {
    got: BTreeSet<Medal>,
}

impl Medals {
    /// 空勋章簿。
    pub fn new() -> Self {
        Self::default()
    }

    /// 已发放的勋章，按枚举顺序，供存档。
    pub fn awarded(&self) -> Vec<Medal> {
        self.got.iter().copied().collect()
    }

    /// 读档。
    pub fn load(&mut self, saved: &[Medal]) {
        self.got = saved.iter().copied().collect();
    }

    /// 是否已拥有。
    pub fn has(&self, m: Medal) -> bool {
        self.got.contains(&m)
    }

    fn grant(&mut self, m: Medal, cond: bool) -> Option<Medal> {
        (cond && self.got.insert(m)).then_some(m)
    }

    /// 一份原初合金订单完成。
    pub fn observe_primal_order(&mut self) -> Option<Medal> {
        self.grant(Medal::Primal, true)
    }

    /// 解析炉完工了一批（`advance` 返回的批次）。
    pub fn observe_resolver(&mut self, _batch: &Batch) -> Option<Medal> {
        self.grant(Medal::Resolver, true)
    }

    /// 恒星熔炉：任一熔炼舱的订单已完成至少一批。
    pub fn observe_star_forge(&mut self, forge: &StarForge) -> Option<Medal> {
        let done = forge
            .chambers
            .iter()
            .filter(|c| c.bay == Bay::Smelt)
            .any(|c| c.order.as_ref().is_some_and(|o| o.done >= 1));
        self.grant(Medal::StarForge, done)
    }

    /// 催化熔炉：至少完成一批，且没有在制批次、残液已全部再生。
    pub fn observe_catalyst(&mut self, forge: &CatalystForge) -> Option<Medal> {
        let ok = forge.done >= 1 && forge.in_flight() == 0 && forge.residue_ml == 0;
        self.grant(Medal::CatalystForge, ok)
    }

    /// 储能塔：当前层数的容量存满（任意层数）。
    pub fn observe_tower(&mut self, tower: &Tower) -> Option<Medal> {
        let full = tower.stored_milli() == tower.capacity() * 1000;
        self.grant(Medal::Vault, full)
    }

    /// 微粒收集：本次推进产出的份数。
    pub fn observe_particles(&mut self, made: u64) -> Option<Medal> {
        self.grant(Medal::ParticleArray, made > 0)
    }

    /// 便捷：推进收集器并检查勋章。
    pub fn advance_collector(&mut self, c: &mut Collector, dt_ms: u64, powered: bool) -> u64 {
        let n = c.advance(dt_ms, powered);
        self.observe_particles(n);
        n
    }
}
