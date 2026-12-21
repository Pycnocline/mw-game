//! 模块化工具后期组：鹤嘴锄与重劈刀两种新形状（刃部、纸样、铸模）、鹤嘴锄的可挖方块、
//! 近战位、工具碎片拆解与熔炼、样板箱、工具属性提示。
//!
//! 全部为整数运算，不依赖时间。新形状不进已有的 [`crate::Shape`]，性能公式与其他刃部相同。
//! 重劈刀的伤害与出手间隔登记册没有给出，这里不写。

use std::collections::BTreeSet;

use crate::cast::Pool;
use crate::material::MaterialTable;
use crate::tool::{Part, Shape, ToolParts};
use crate::tools_modular_tools_2::MATERIALS;

mod bench;

pub use bench::{
    chest_page, tooltip, PartTip, PatternChest, ShardBag, ShardError, SHARDS_PER_UNIT,
};

/// 本组的两种新形状。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LaterShape {
    /// 鹤嘴锄：一把顶斧与锹。
    Mattock,
    /// 重劈刀：重型近战。
    Cleaver,
}

impl LaterShape {
    /// 两种形状。
    pub const ALL: [LaterShape; 2] = [LaterShape::Mattock, LaterShape::Cleaver];

    /// 标识里的键名。
    pub fn key(self) -> &'static str {
        match self {
            LaterShape::Mattock => "mattock",
            LaterShape::Cleaver => "cleaver",
        }
    }

    /// 整件工具标识 `base:tool_{形状}`。
    pub fn tool_id(self) -> String {
        format!("base:tool_{}", self.key())
    }

    /// 刃部标识 `base:blade_{形状}_{材料}`。
    pub fn blade_id(self, material: &str) -> String {
        format!("base:blade_{}_{material}", self.key())
    }

    /// 纸样标识 `base:pattern_{形状}`。
    pub fn pattern_id(self) -> String {
        format!("base:pattern_{}", self.key())
    }

    /// 铸模标识 `base:mold_{形状}`。
    pub fn mold_id(self) -> String {
        format!("base:mold_{}", self.key())
    }
}

/// 两种形状 × 9 种材料，共 18 个刃部标识。
pub fn all_blade_ids() -> Vec<String> {
    LaterShape::ALL
        .into_iter()
        .flat_map(|s| MATERIALS.into_iter().map(move |m| s.blade_id(m)))
        .collect()
}

/// 刃部的材料用量：2 份，同其他刃部。
pub fn blade_units() -> u32 {
    Part::Blade.units()
}

/// 由新形状组装的工具。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaterTool {
    /// 形状。
    pub shape: LaterShape,
    /// 刃部材料键名。
    pub blade: String,
    /// 握柄材料键名。
    pub handle: String,
    /// 箍件材料键名。
    pub binding: String,
}

impl LaterTool {
    /// 最终性能，公式与已有形状相同（刃部硬度、效率、特性，握柄系数与箍件加值定耐久）。
    pub fn stats(&self, table: &MaterialTable) -> Option<crate::tool::Stats> {
        ToolParts {
            shape: Shape::Pickaxe,
            blade: self.blade.clone(),
            handle: self.handle.clone(),
            binding: self.binding.clone(),
        }
        .stats(table)
    }
}

/// 方块的挖掘类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DigClass {
    /// 土。
    Dirt,
    /// 沙。
    Sand,
    /// 砾。
    Gravel,
    /// 木类。
    Wood,
    /// 岩石。
    Rock,
}

/// 鹤嘴锄能否挖该类方块：土、沙、砾与木类可以，岩石不行（与硬度等级无关）。
pub fn mattock_can_dig(class: DigClass) -> bool {
    !matches!(class, DigClass::Rock)
}

/// 近战武器，同占一个近战位。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Melee {
    /// 剑。
    Sword,
    /// 矛。
    Spear,
    /// 重劈刀。
    Cleaver,
}

/// 近战位：同一时刻只放一件近战武器。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct MeleeSlot {
    held: Option<Melee>,
}

impl MeleeSlot {
    /// 换上一件近战武器，返回被换下的那件。
    pub fn equip(&mut self, w: Melee) -> Option<Melee> {
        self.held.replace(w)
    }

    /// 当前手持。
    pub fn held(&self) -> Option<Melee> {
        self.held
    }
}

/// 铸模或浇铸失败的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoldError {
    /// 首次压模需要一个同形状的木部件。
    NeedWoodPart,
    /// 该形状还没有铸模。
    NoMold,
    /// 手工成形的材料（木、燧石、骨）不走浇铸。
    NotCastable,
    /// 熔池里的液体不足一个部件。
    Insufficient,
}

/// 新形状的铸模集合，规则同已有铸模：首次用木部件压出，之后反复使用。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct LaterMolds {
    have: BTreeSet<LaterShape>,
}

impl LaterMolds {
    /// 是否已有该形状的铸模。
    pub fn has(&self, s: LaterShape) -> bool {
        self.have.contains(&s)
    }

    /// 压模：新压出返回 `Ok(true)`（耗掉木部件）；已有返回 `Ok(false)`，不耗。
    pub fn press(&mut self, s: LaterShape, has_wood_part: bool) -> Result<bool, MoldError> {
        if self.has(s) {
            return Ok(false);
        }
        if !has_wood_part {
            return Err(MoldError::NeedWoodPart);
        }
        self.have.insert(s);
        Ok(true)
    }

    /// 浇铸一个刃部：需要铸模，整份扣除，不足不开浇，失败时熔池不变。
    pub fn cast_blade(
        &self,
        pool: &mut Pool,
        material: &str,
        s: LaterShape,
    ) -> Result<(), MoldError> {
        if crate::tools_modular_tools_3::CARVABLE.contains(&material) {
            return Err(MoldError::NotCastable);
        }
        if !self.has(s) {
            return Err(MoldError::NoMold);
        }
        if pool.cast(material, Part::Blade) {
            Ok(())
        } else {
            Err(MoldError::Insufficient)
        }
    }
}
