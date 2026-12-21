//! 恒星熔炉升级节点：12 个节点的标识、点数、效果与前置，以及按标识还原升级树。
//!
//! 节点的购买、重置与折算加成在 [`crate::star_upgrades`]，这里补“标识到节点、节点到效果”的
//! 对照，供数据与界面使用。点数与效果取登记册说明列，前置取设计的提议 A，整数、无时钟。

use crate::star_upgrades::{Branch, BuyError, Node, Tree, ALL};

/// 全部节点的点数合计。
pub const TOTAL_POINTS: u64 = 35;

/// 节点效果，参数取说明列。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// 熔炼舱并行 +k。
    SmeltParallelPlusK,
    /// 熔融舱并行 +k。
    MoltenParallelPlusK,
    /// 等离子舱并行 +1。
    PlasmaParallelPlus(u32),
    /// 每分钟耗量减百分之几。
    FuelSaving(u32),
    /// 核温加几度。
    HeatBonus(u32),
    /// 批时长减百分之几。
    CycleCut(u32),
    /// 重新点火费用减几份。
    IgniteDiscount(u64),
    /// 燃料里程碑阈值降为每几份一点。
    MarkThreshold(u64),
    /// 换档过渡期不额外耗燃料。
    NoTransitionFuel,
    /// 开放最终材料配方。
    FinalLicense,
}

/// 节点的物品（数据）标识。
pub fn node_id(n: Node) -> &'static str {
    match n {
        Node::SmeltParallel => "base:star_forge_up_smelt_parallel",
        Node::MeltParallel => "base:star_forge_up_molten_parallel",
        Node::PlasmaParallel => "base:star_forge_up_plasma_parallel",
        Node::FuelSaving1 => "base:star_forge_up_fuel_saving_1",
        Node::FuelSaving2 => "base:star_forge_up_fuel_saving_2",
        Node::HeatBoost => "base:star_forge_up_heat_boost",
        Node::CycleCut1 => "base:star_forge_up_cycle_cut_1",
        Node::CycleCut2 => "base:star_forge_up_cycle_cut_2",
        Node::IgniteSaving => "base:star_forge_up_ignite_saving",
        Node::MarkBoost => "base:star_forge_up_mark_boost",
        Node::HeatRecycle => "base:star_forge_up_heat_recycle",
        Node::FinalLicense => "base:star_forge_up_final_license",
    }
}

/// 由标识找节点，未知标识返回 `None`。
pub fn node_from_id(id: &str) -> Option<Node> {
    ALL.into_iter().find(|&n| node_id(n) == id)
}

/// 节点效果。
pub fn effect(n: Node) -> Effect {
    match n {
        Node::SmeltParallel => Effect::SmeltParallelPlusK,
        Node::MeltParallel => Effect::MoltenParallelPlusK,
        Node::PlasmaParallel => Effect::PlasmaParallelPlus(1),
        Node::FuelSaving1 | Node::FuelSaving2 => Effect::FuelSaving(5),
        Node::HeatBoost => Effect::HeatBonus(500),
        Node::CycleCut1 | Node::CycleCut2 => Effect::CycleCut(10),
        Node::IgniteSaving => Effect::IgniteDiscount(50),
        Node::MarkBoost => Effect::MarkThreshold(800),
        Node::HeatRecycle => Effect::NoTransitionFuel,
        Node::FinalLicense => Effect::FinalLicense,
    }
}

/// 直接前置节点（提议 A）。其余前置（等离子舱已建成、本分支已分配点数）见 [`other_requirement`]。
pub fn prerequisites(n: Node) -> &'static [Node] {
    match n {
        Node::CycleCut2 => &[Node::CycleCut1],
        Node::FuelSaving2 => &[Node::FuelSaving1],
        Node::FinalLicense => &[Node::HeatBoost, Node::PlasmaParallel],
        _ => &[],
    }
}

/// 节点以外的前置条件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Other {
    /// 需要已建成等离子舱。
    PlasmaBayBuilt,
    /// 需要本分支已分配至少这么多点。
    BranchPoints(Branch, u64),
}

/// 节点的非节点前置，没有则为 `None`。
pub fn other_requirement(n: Node) -> Option<Other> {
    match n {
        Node::PlasmaParallel => Some(Other::PlasmaBayBuilt),
        Node::MarkBoost => Some(Other::BranchPoints(Branch::Saving, 3)),
        _ => None,
    }
}

/// 按标识还原升级树的失败原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadError {
    /// 未知标识。
    UnknownId(String),
    /// 某节点买不了。
    Buy(Node, BuyError),
}

/// 按购买顺序用标识重放升级树，点数取 `earned`；任何一步失败整体失败。
pub fn tree_from_ids(ids: &[&str], plasma_built: bool, earned: u64) -> Result<Tree, LoadError> {
    let mut tree = Tree::default();
    tree.plasma_built = plasma_built;
    for id in ids {
        let n = node_from_id(id).ok_or_else(|| LoadError::UnknownId((*id).to_owned()))?;
        tree.buy(n, earned).map_err(|e| LoadError::Buy(n, e))?;
    }
    Ok(tree)
}
