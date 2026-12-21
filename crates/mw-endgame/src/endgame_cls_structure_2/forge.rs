//! 恒星熔炉的三个控制台：点火器、燃烧档控制台、星痕升级台。

use crate::star_core::{Core, Perks, IGNITE_FUEL, MAX_LEVEL};
use crate::star_forge::{Bay, Forge};
use crate::star_upgrades::{BuyError, Node, Tree};

/// 熄火后再点火要付的燃料份数：基础 100 份，点火优化节点减 50 份。
pub fn ignite_cost(perks: &Perks) -> u64 {
    IGNITE_FUEL.saturating_sub(perks.ignite_discount)
}

/// 燃烧档控制台上一档的读数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BurnReadout {
    /// 燃烧档。
    pub level: u8,
    /// 核温，度（含节点加成）。
    pub temp: u32,
    /// 每分钟耗燃料，千分之一份。
    pub fuel_per_min_milli: u64,
    /// 各舱在该档的并行数；等离子舱未到 3 档为 `None`（不能工作）。
    pub bays: Vec<(Bay, Option<u32>)>,
}

/// 选择燃烧档 `level`（1 到 5）时控制台显示的内容，档位非法返回 `None`。
pub fn burn_readout(level: u8, perks: &Perks) -> Option<BurnReadout> {
    if !(1..=MAX_LEVEL).contains(&level) {
        return None;
    }
    let k = level as u64;
    let bays = [Bay::Smelt, Bay::Melt, Bay::Plasma]
        .into_iter()
        .map(|b| {
            let ok = b != Bay::Plasma || level >= 3;
            (b, ok.then(|| b.parallel(level, perks)))
        })
        .collect();
    Some(BurnReadout {
        level,
        temp: 5_000 + 2_000 * level as u32 + perks.heat_bonus,
        fuel_per_min_milli: k * k * (100 - perks.fuel_saving_pct.min(100)) as u64 * 100,
        bays,
    })
}

/// 星痕升级台上的两条里程碑进度与点数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpgradeView {
    /// 累计已得点数。
    pub earned: u64,
    /// 已分配点数。
    pub spent: u64,
    /// 距下一点的燃料份数。
    pub fuel_to_next: u64,
    /// 距下一点的批数。
    pub batches_to_next: u64,
}

impl UpgradeView {
    /// 可分配点数。
    pub fn free(&self) -> u64 {
        self.earned.saturating_sub(self.spent)
    }
}

/// 升级台读数。
pub fn upgrade_view(core: &Core, tree: &Tree) -> UpgradeView {
    let perks = tree.perks();
    let (fuel_to_next, batches_to_next) = core.to_next(&perks);
    UpgradeView {
        earned: core.points_earned(&perks),
        spent: tree.spent(),
        fuel_to_next,
        batches_to_next,
    }
}

/// 在升级台分配一点：可用点数取累计已得减已花。
pub fn assign(core: &Core, tree: &mut Tree, node: Node) -> Result<(), BuyError> {
    let earned = core.points_earned(&tree.perks());
    tree.buy(node, earned)
}

/// 所有舱都没有在制或待开的批次。
pub fn all_idle(forge: &Forge) -> bool {
    forge
        .chambers
        .iter()
        .filter_map(|c| c.order.as_ref())
        .all(|o| o.waiting == 0 && o.running.is_empty())
}

/// 空闲时免费重置全部节点，有舱在工作时拒绝并返回 `false`。
pub fn reset_if_idle(tree: &mut Tree, forge: &Forge) -> bool {
    tree.reset(all_idle(forge))
}
