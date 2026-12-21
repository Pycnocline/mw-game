//! 区域建造器后期组的状态与只读视图。
//!
//! 世界宿主还没有接进来：建造器改动的格子记在本组自带的“格子账本”里（方块编号与格子版本），
//! 撤销按账本里的版本复核。账本总格数有上限，超过就拒绝，不静默截断。

use mw_gear::tools_area_builder_later::modes::{dotted_line_visible, DOTTED_LINE_MS};
use mw_gear::tools_area_builder_later::undo::UndoLog;
use mw_gear::tools_area_builder_later::{Builder, Cell, Tier, Upgrade};
use std::collections::BTreeMap;

/// 账本最多记多少格。
pub(crate) const LEDGER_CAP: usize = 4096;

pub(crate) const UPGRADES: [(Upgrade, &str); 2] =
    [(Upgrade::Rate, "rate"), (Upgrade::Saving, "saving")];

pub(crate) fn tier_key(t: Tier) -> &'static str {
    ["l1", "l2", "l3"][Tier::ALL.iter().position(|x| *x == t).unwrap_or(0)]
}

pub(crate) fn upgrade_key(u: Upgrade) -> &'static str {
    UPGRADES
        .iter()
        .find(|(x, _)| *x == u)
        .map_or("", |(_, k)| k)
}

/// 复制下来的区域：三轴边长与按 x、y、z 顺序排列的方块编号。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Clip {
    pub dims: [u32; 3],
    pub blocks: Vec<u32>,
}

/// 本组的全部运行状态。
#[derive(Default)]
pub(crate) struct AreaLater {
    pub builders: BTreeMap<u32, Builder>,
    /// 格子账本：格坐标到（方块编号，格子版本）。
    pub world: BTreeMap<Cell, (u32, u32)>,
    pub undo: UndoLog,
    pub clip: Option<Clip>,
    pub stakes: Vec<Cell>,
    /// 卷尺虚线放下的游戏毫秒。
    pub dotted: Option<u64>,
}

/// 单台建造器的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AreaBuilderView {
    /// 编号。
    pub id: u32,
    /// 型号键名：`l1`、`l2`、`l3`。
    pub tier: String,
    /// 区域每条边的上限。
    pub edge_limit: u32,
    /// 已装升级件键名。
    pub upgrades: Vec<String>,
    /// 是否装了取料接口件。
    pub link: bool,
    /// 每秒块数。
    pub rate: u64,
    /// 单块耗能。
    pub energy_per_block: u64,
    /// 满速每秒耗能。
    pub power_per_s: u64,
}

/// 本组只读视图。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AreaLaterView {
    /// 建造器，按编号升序。
    pub builders: Vec<AreaBuilderView>,
    /// 格子账本里非空的格：（坐标，方块编号，格子版本）。
    pub cells: Vec<(Cell, u32, u32)>,
    /// 现存撤销记录条数。
    pub undo_depth: usize,
    /// 复制记录的三轴边长。
    pub clip_dims: Option<[u32; 3]>,
    /// 测绘桩。
    pub stakes: Vec<Cell>,
    /// 卷尺虚线此刻是否还显示（停留 [`DOTTED_LINE_MS`] 毫秒）。
    pub dotted_visible: bool,
}

pub(crate) fn view(a: &AreaLater, now_ms: u64) -> AreaLaterView {
    debug_assert_eq!(DOTTED_LINE_MS, 60_000);
    AreaLaterView {
        builders: a
            .builders
            .iter()
            .map(|(&id, b)| AreaBuilderView {
                id,
                tier: tier_key(b.tier).into(),
                edge_limit: b.tier.edge_limit(),
                upgrades: b.upgrades.iter().map(|u| upgrade_key(*u).into()).collect(),
                link: b.link,
                rate: b.rate(),
                energy_per_block: b.energy_per_block(),
                power_per_s: b.power_per_s(),
            })
            .collect(),
        cells: a.world.iter().map(|(c, &(b, v))| (*c, b, v)).collect(),
        undo_depth: a.undo.len(),
        clip_dims: a.clip.as_ref().map(|c| c.dims),
        stakes: a.stakes.clone(),
        dotted_visible: a.dotted.is_some_and(|t| dotted_line_visible(t, now_ms)),
    }
}
