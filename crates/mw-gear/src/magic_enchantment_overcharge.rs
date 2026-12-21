//! 工具模块与超限：普通上限、超限台、超限成本，以及丰采、自熔、精取、谐修与护甲模块。
//!
//! 数值只取登记册说明列：速度、范围、耐久节省普通上限 3 级，丰采 2 级；超限至多 2 级，
//! 每工具超限合计不超过 3；超限一级成本刚 16、炽 16，二级刚 32、炽 32，拆下返还一半；
//! 丰采每 4 次采掘 +1 份；自熔多耗 1、精取多耗 2 点耐久；谐修每 30 秒耗刚 1 修复 1 点；
//! 护甲模块位每件 2 个。全部整数，无随机，只看游戏毫秒。

use std::collections::BTreeMap;

/// 单个模块可超限的最多级数。
pub const OVER_PER_MODULE: u8 = 2;
/// 每件工具超限级数合计上限。
pub const OVER_PER_TOOL: u8 = 3;
/// 丰采：每多少次采掘多 1 份产出。
pub const YIELD_EVERY: u32 = 4;
/// 自熔每次多耗的耐久。
pub const SMELT_EXTRA_WEAR: u32 = 1;
/// 精取每次多耗的耐久。
pub const PRECISE_EXTRA_WEAR: u32 = 2;
/// 谐修的修复周期（游戏毫秒）。
pub const MEND_PERIOD_MS: u32 = 30_000;
/// 每件谐织盔甲的模块位数。
pub const ARMOR_MODULE_SLOTS: usize = 2;

/// 有等级的工具模块。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Leveled {
    /// 采掘速度。
    Speed,
    /// 范围。
    Range,
    /// 耐久节省。
    Save,
    /// 丰采。
    Yield,
}

impl Leveled {
    /// 普通上限级数。
    pub fn normal_cap(self) -> u8 {
        if self == Leveled::Yield {
            2
        } else {
            3
        }
    }
}

/// 超限成本：刚与炽的数量。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cost {
    /// 刚。
    pub rigid: u32,
    /// 炽。
    pub heat: u32,
}

/// 第 `step`（1 或 2）级超限的成本；其他级数没有。
pub fn overcharge_cost(step: u8) -> Option<Cost> {
    match step {
        1 => Some(Cost {
            rigid: 16,
            heat: 16,
        }),
        2 => Some(Cost {
            rigid: 32,
            heat: 32,
        }),
        _ => None,
    }
}

/// 拆下超限二级的返还：成本的一半。一级拆下说明列没写，返回 `None`。
pub fn overcharge_refund(step: u8) -> Option<Cost> {
    (step == 2)
        .then(|| overcharge_cost(2))
        .flatten()
        .map(|c| Cost {
            rigid: c.rigid / 2,
            heat: c.heat / 2,
        })
}

/// 设置模块等级的错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LevelError {
    /// 超过普通上限需要超限台。
    NeedsTable,
    /// 单个模块超限超过 2 级。
    OverModule,
    /// 整件工具超限合计超过 3 级。
    OverTool,
}

/// 一件工具上的有等级模块。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolModules {
    levels: BTreeMap<Leveled, u8>,
}

impl ToolModules {
    /// 没有模块的工具。
    pub fn new() -> ToolModules {
        ToolModules::default()
    }

    /// 某模块当前等级。
    pub fn level(&self, m: Leveled) -> u8 {
        self.levels.get(&m).copied().unwrap_or(0)
    }

    /// 整件工具已用的超限级数。
    pub fn over_used(&self) -> u8 {
        self.levels
            .iter()
            .map(|(m, l)| l.saturating_sub(m.normal_cap()))
            .sum()
    }

    /// 把模块设为 `level` 级；超过普通上限的部分要在超限台（`at_table`）操作。
    /// 失败不改状态。
    pub fn set_level(&mut self, m: Leveled, level: u8, at_table: bool) -> Result<(), LevelError> {
        let over = level.saturating_sub(m.normal_cap());
        if over > 0 && !at_table {
            return Err(LevelError::NeedsTable);
        }
        if over > OVER_PER_MODULE {
            return Err(LevelError::OverModule);
        }
        let others = self.over_used() - self.level(m).saturating_sub(m.normal_cap());
        if others + over > OVER_PER_TOOL {
            return Err(LevelError::OverTool);
        }
        self.levels.insert(m, level);
        Ok(())
    }
}

/// 丰采计数：每采掘 4 次，第 4 次额外 +1 份，确定性。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct YieldCounter {
    count: u32,
}

impl YieldCounter {
    /// 采掘一次，返回这次额外的份数（0 或 1）。
    pub fn mine(&mut self) -> u32 {
        self.count += 1;
        if self.count % YIELD_EVERY == 0 {
            1
        } else {
            0
        }
    }
}

/// 自熔采掘一次的耐久：基础耗损加 1。
pub fn smelt_wear(base: u32) -> u32 {
    base + SMELT_EXTRA_WEAR
}

/// 精取采掘一次的耐久：基础耗损加 2。
pub fn precise_wear(base: u32) -> u32 {
    base + PRECISE_EXTRA_WEAR
}

/// 谐修计时：背包有谐导棒时每 30 秒耗刚 1、修复 1 点耐久。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mend {
    acc_ms: u32,
}

impl Mend {
    /// 经过 `dt_ms` 毫秒；`wear` 是工具磨损，`rigid` 是可用的刚。返回修复点数。
    /// 没有谐导棒时不计时；缺刚或无磨损时停在满周期，条件恢复后立刻修复。
    pub fn advance(&mut self, dt_ms: u32, has_rod: bool, wear: &mut u32, rigid: &mut u32) -> u32 {
        if !has_rod {
            return 0;
        }
        self.acc_ms += dt_ms;
        let mut fixed = 0;
        while self.acc_ms >= MEND_PERIOD_MS {
            if *wear == 0 || *rigid == 0 {
                self.acc_ms = MEND_PERIOD_MS;
                break;
            }
            *wear -= 1;
            *rigid -= 1;
            fixed += 1;
            self.acc_ms -= MEND_PERIOD_MS;
        }
        fixed
    }
}

/// 护甲部位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    /// 头盔。
    Helmet,
    /// 护腿。
    Leggings,
    /// 靴子。
    Boots,
}

/// 护甲模块。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmorModule {
    /// 缓冲：靴子，免摔落伤害。
    Cushion,
    /// 水行：头盔，水下呼吸 ×3。
    Gill,
    /// 疾行：护腿，步行速度 +10%。
    Pace,
}

impl ArmorModule {
    /// 专用部位。
    pub fn piece(self) -> Piece {
        match self {
            ArmorModule::Cushion => Piece::Boots,
            ArmorModule::Gill => Piece::Helmet,
            ArmorModule::Pace => Piece::Leggings,
        }
    }
}

/// 装护甲模块的错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArmorError {
    /// 模块不适用于这个部位。
    WrongPiece,
    /// 两个模块位已满。
    Full,
}

/// 一件谐织盔甲上的模块。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArmorPiece {
    piece: Piece,
    mods: Vec<ArmorModule>,
}

impl ArmorPiece {
    /// 新的一件盔甲。
    pub fn new(piece: Piece) -> ArmorPiece {
        ArmorPiece {
            piece,
            mods: Vec::new(),
        }
    }

    /// 装入模块。
    pub fn install(&mut self, m: ArmorModule) -> Result<(), ArmorError> {
        if m.piece() != self.piece {
            return Err(ArmorError::WrongPiece);
        }
        if self.mods.len() >= ARMOR_MODULE_SLOTS {
            return Err(ArmorError::Full);
        }
        self.mods.push(m);
        Ok(())
    }

    /// 摔落伤害：装了缓冲则免除。
    pub fn fall_damage(&self, base: u32) -> u32 {
        if self.mods.contains(&ArmorModule::Cushion) {
            0
        } else {
            base
        }
    }

    /// 水下呼吸时长：装了水行则 ×3。
    pub fn breath_ms(&self, base: u32) -> u32 {
        base * if self.mods.contains(&ArmorModule::Gill) {
            3
        } else {
            1
        }
    }

    /// 步行速度（千分比基准下的值）：装了疾行则 +10%，向下取整。
    pub fn walk_speed(&self, base: u32) -> u32 {
        if self.mods.contains(&ArmorModule::Pace) {
            base + base / 10
        } else {
            base
        }
    }
}
