//! 模块化工具组的规则：握柄与箍件取值、纸样与铸模、刻模台与浇铸台、野外修补包、
//! 修复台、加速与加固与伐木改装件。
//!
//! 全部为整数运算，只依赖调用方传入的游戏日与方块坐标，同样输入得到同样结果。

mod mods;
mod repair;

pub use mods::{
    fell_tree, Mod, ModError, Mods, Pos, HASTE_PERCENT, REINFORCE_PERCENT, TIMBER_MAX_BLOCKS,
};
pub use repair::{
    batch_repair, dismantle_refund, KitError, KitLedger, BENCH_REFUND_PERCENT,
    REPAIR_KIT_DAILY_LIMIT, REPAIR_KIT_PERCENT,
};

use std::collections::BTreeSet;

use crate::cast::Pool;
use crate::material::MaterialTable;
use crate::tool::{Part, Shape};

/// 不经熔炼、由刻模台直接成形的材料键名。
pub const CARVABLE: [&str; 3] = ["wood", "flint", "bone"];

/// 一种可成形的部件：某形状的刃部、握柄或箍件，对应 9 张纸样与 9 个铸模。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartKind {
    /// 指定形状的刃部。
    Blade(Shape),
    /// 握柄。
    Handle,
    /// 箍件。
    Binding,
}

impl PartKind {
    /// 纸样与铸模共用的键名：形状名，或 `handle`、`binding`。
    pub fn key(self) -> &'static str {
        match self {
            PartKind::Blade(s) => s.key(),
            PartKind::Handle => "handle",
            PartKind::Binding => "binding",
        }
    }

    /// 对应的部件种类，决定用料份数。
    pub fn part(self) -> Part {
        match self {
            PartKind::Blade(_) => Part::Blade,
            PartKind::Handle => Part::Handle,
            PartKind::Binding => Part::Binding,
        }
    }
}

/// 握柄的耐久系数（百分比）；材料不存在或不可做握柄（如燧石）时为 `None`。
pub fn handle_coef(table: &MaterialTable, material: &str) -> Option<u32> {
    table.get(material)?.handle
}

/// 箍件的固定耐久加值；材料不存在时为 `None`。
pub fn binding_bonus(table: &MaterialTable, material: &str) -> Option<u32> {
    Some(table.get(material)?.binding)
}

/// 刻模台成形失败的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarveError {
    /// 没有对应的纸样。
    NoPattern,
    /// 材料需要熔炼浇铸，不能手工成形。
    NotCarvable,
    /// 材料不可做握柄。
    NotHandle,
}

/// 刻模台：用纸样把木、燧石、骨直接成形为部件，不需要熔炼。
pub fn carve(
    table: &MaterialTable,
    has_pattern: bool,
    material: &str,
    kind: PartKind,
) -> Result<(), CarveError> {
    if !has_pattern {
        return Err(CarveError::NoPattern);
    }
    if !CARVABLE.contains(&material) || table.get(material).is_none() {
        return Err(CarveError::NotCarvable);
    }
    if kind == PartKind::Handle && handle_coef(table, material).is_none() {
        return Err(CarveError::NotHandle);
    }
    Ok(())
}

/// 铸模或浇铸失败的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoldError {
    /// 首次压模需要一个同形状的木部件。
    NeedWoodPart,
    /// 该形状还没有铸模。
    NoMold,
    /// 手工成形的材料不走浇铸。
    NotCastable,
    /// 熔池里的液体不足一个部件。
    Insufficient,
}

/// 已压出的铸模集合：首次用某形状时压出，之后反复使用。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MoldSet {
    keys: BTreeSet<&'static str>,
}

impl MoldSet {
    /// 是否已有该形状的铸模。
    pub fn has(&self, kind: PartKind) -> bool {
        self.keys.contains(kind.key())
    }

    /// 用一个木部件压模。新压出返回 `Ok(true)`（耗掉木部件）；已有铸模返回 `Ok(false)`，不耗。
    pub fn press(&mut self, kind: PartKind, has_wood_part: bool) -> Result<bool, MoldError> {
        if self.has(kind) {
            return Ok(false);
        }
        if !has_wood_part {
            return Err(MoldError::NeedWoodPart);
        }
        self.keys.insert(kind.key());
        Ok(true)
    }

    /// 浇铸台：金属部件必须有铸模，整份扣除熔池，不足一个部件不开浇，失败时熔池不变。
    pub fn cast(&self, pool: &mut Pool, material: &str, kind: PartKind) -> Result<(), MoldError> {
        if CARVABLE.contains(&material) {
            return Err(MoldError::NotCastable);
        }
        if !self.has(kind) {
            return Err(MoldError::NoMold);
        }
        if pool.cast(material, kind.part()) {
            Ok(())
        } else {
            Err(MoldError::Insufficient)
        }
    }
}
