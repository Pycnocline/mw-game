//! 工具部件、最终性能与损坏修复。

use crate::cast::UNITS_PER_PART_UNIT;
use crate::material::{Material, MaterialTable};

/// 刃部形状，决定工具种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Shape {
    Pickaxe,
    Axe,
    Shovel,
    Hammer,
    Knife,
    Sword,
    Spear,
}

impl Shape {
    pub const ALL: [Shape; 7] = [
        Shape::Pickaxe,
        Shape::Axe,
        Shape::Shovel,
        Shape::Hammer,
        Shape::Knife,
        Shape::Sword,
        Shape::Spear,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Shape::Pickaxe => "pickaxe",
            Shape::Axe => "axe",
            Shape::Shovel => "shovel",
            Shape::Hammer => "hammer",
            Shape::Knife => "knife",
            Shape::Sword => "sword",
            Shape::Spear => "spear",
        }
    }

    pub fn from_key(key: &str) -> Option<Shape> {
        Shape::ALL.into_iter().find(|s| s.key() == key)
    }
}

/// 部件种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Blade,
    Handle,
    Binding,
}

impl Part {
    /// 材料用量（份）：刃部 2、握柄 1、箍件 1。
    pub fn units(self) -> u32 {
        match self {
            Part::Blade => 2,
            Part::Handle | Part::Binding => 1,
        }
    }

    /// 浇铸需要的微份数。
    pub fn cost_micro(self) -> u32 {
        self.units() * UNITS_PER_PART_UNIT
    }
}

/// 一把工具用到的三个部件材料，键名取自材料表。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolParts {
    pub shape: Shape,
    pub blade: String,
    pub handle: String,
    pub binding: String,
}

/// 工具最终性能，界面直接显示。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stats {
    pub hardness: u8,
    pub efficiency: u32,
    pub durability: u32,
    /// 来自刃部的特性。
    pub traits: Vec<String>,
}

impl ToolParts {
    /// 按材料表算最终性能。握柄材料不可做握柄或键名不存在时返回 `None`。
    pub fn stats(&self, table: &MaterialTable) -> Option<Stats> {
        let blade: &Material = table.get(&self.blade)?;
        let coef = table.get(&self.handle)?.handle?;
        let bind = table.get(&self.binding)?.binding;
        Some(Stats {
            hardness: blade.hardness,
            efficiency: blade.efficiency,
            durability: blade.durability * coef / 100 + bind,
            traits: blade.traits.clone(),
        })
    }
}

/// 破坏时间（毫秒）：方块硬度值 ÷ 效率，向上取整。
pub fn break_time_ms(block_value: u32, efficiency: u32) -> u32 {
    (block_value * 1000).div_ceil(efficiency.max(1))
}

/// 一次修复的结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Repair {
    /// 实际恢复的耐久。
    pub restored: u32,
    /// 实际消耗的份数，已修满后多余的份不扣。
    pub used: u32,
    /// 最后一份溢出、没有用上的耐久。
    pub overflow: u32,
}

/// 一把具体的工具：部件加磨损。耐久归零为“损坏”，不消失。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolState {
    pub parts: ToolParts,
    pub wear: u32,
}

impl ToolState {
    pub fn new(parts: ToolParts) -> Self {
        Self { parts, wear: 0 }
    }

    pub fn is_broken(&self, max: u32) -> bool {
        self.wear >= max
    }

    pub fn remaining(&self, max: u32) -> u32 {
        max.saturating_sub(self.wear)
    }

    /// 使用一次，磨损加 `amount`，返回使用后是否已损坏。损坏的工具不再磨损。
    pub fn use_once(&mut self, max: u32, amount: u32) -> bool {
        if !self.is_broken(max) {
            self.wear = (self.wear + amount).min(max);
        }
        self.is_broken(max)
    }

    /// 能否挖硬度等级为 `level` 的方块。损坏的工具不能挖。
    pub fn can_mine(&self, stats: &Stats, level: u8) -> bool {
        !self.is_broken(stats.durability) && stats.hardness >= level
    }

    /// 每份修复材料恢复的耐久：最大耐久的四分之一，向下取整，至少 1。
    pub fn repair_per_unit(max: u32) -> u32 {
        (max / 4).max(1)
    }

    /// 投入 `units` 份刃部材料修复，只算不改。
    pub fn preview_repair(&self, max: u32, units: u32) -> Repair {
        let per = Self::repair_per_unit(max);
        let need = self.wear.min(max);
        let used = need.div_ceil(per).min(units);
        let restored = (used * per).min(need);
        let overflow = if used == 0 { 0 } else { used * per - restored };
        Repair {
            restored,
            used,
            overflow,
        }
    }

    pub fn repair(&mut self, max: u32, units: u32) -> Repair {
        let r = self.preview_repair(max, units);
        self.wear -= r.restored;
        r
    }

    /// 存档字节，放进物品附加数据。
    pub fn to_bytes(&self) -> Vec<u8> {
        let p = &self.parts;
        format!(
            "{}|{}|{}|{}|{}",
            p.shape.key(),
            p.blade,
            p.handle,
            p.binding,
            self.wear
        )
        .into_bytes()
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let text = std::str::from_utf8(bytes).ok()?;
        let mut it = text.split('|');
        let parts = ToolParts {
            shape: Shape::from_key(it.next()?)?,
            blade: it.next()?.to_string(),
            handle: it.next()?.to_string(),
            binding: it.next()?.to_string(),
        };
        let wear = it.next()?.parse().ok()?;
        if it.next().is_some() {
            return None;
        }
        Some(Self { parts, wear })
    }
}
