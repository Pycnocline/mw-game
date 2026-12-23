//! 工业结构规则（2/2）：结构蓝图与控制器对应、按蓝图展开成格子、炉衬温度上限与耐火砖消耗、煤的加工时长、冷却液用量。
//!
//! 全部为整数运算，只依赖调用方传入的游戏时间。温度单位为毫度。

use crate::blueprint::{Blueprint, Cell, Facing};
use mw_world::{coord, BlockPos};

/// 炉衬每层支撑的批数，开第 1、21、41……批时扣 1 块耐火砖。
pub const BATCHES_PER_BRICK: u64 = 20;
/// 机房每秒耗冷却液（毫升）。
pub const ROOM_COOLANT_ML_PER_S: u64 = 10;
/// 冷却器每块热锭耗冷却液（毫升）。
pub const COOLER_COOLANT_ML_PER_INGOT: u64 = 30;

/// 12 种结构蓝图：蓝图 id、控制器 id 前缀、控制器最低与最高档位。
pub const BLUEPRINTS: [(&str, &str, u8, u8); 11] = [
    ("base:blueprint_smelter", "base:smelter_controller", 1, 4),
    ("base:blueprint_forming", "base:forming_controller", 2, 6),
    ("base:blueprint_foundry", "base:foundry_controller", 3, 6),
    (
        "base:blueprint_ore_complex",
        "base:ore_complex_controller",
        2,
        6,
    ),
    ("base:blueprint_chem", "base:chem_controller", 2, 6),
    ("base:blueprint_tower", "base:tower_controller", 2, 5),
    (
        "base:blueprint_assembly_line",
        "base:assembly_line_controller",
        3,
        7,
    ),
    (
        "base:blueprint_server_room",
        "base:server_room_controller",
        2,
        5,
    ),
    ("base:blueprint_culture", "base:culture_controller", 2, 4),
    (
        "base:blueprint_compartment_tank",
        "base:compartment_tank_controller",
        1,
        4,
    ),
    ("base:blueprint_beam", "base:beam_controller", 4, 7),
];

/// 蓝图 `blueprint_id` 对应的全部控制器 id，按档位升序；不是蓝图返回空。
pub fn controllers_of(blueprint_id: &str) -> Vec<String> {
    BLUEPRINTS
        .iter()
        .filter(|b| b.0 == blueprint_id)
        .flat_map(|&(_, prefix, lo, hi)| (lo..=hi).map(move |t| format!("{prefix}_t{t}")))
        .collect()
}

/// 蓝图展开到世界里的一格：位置与允许的方块（按蓝图的名字解析后的编号）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewCell {
    /// 世界坐标。
    pub pos: BlockPos,
    /// 该格允许的方块。
    pub allowed: Vec<mw_world::BlockId>,
}

fn allowed(c: &Cell) -> &[mw_world::BlockId] {
    match &c.slot {
        crate::Slot::Shell { allowed, .. } | crate::Slot::Port { allowed, .. } => allowed,
    }
}

/// 把蓝图按控制器位置 `origin`、朝向 `facing` 和伸缩节数 `segments`（无伸缩段时忽略）展开成格子，按位置排序。
pub fn preview(
    bp: &Blueprint,
    origin: BlockPos,
    facing: Facing,
    segments: u32,
) -> Vec<PreviewCell> {
    let mut cells: Vec<(Cell, [i32; 3])> = bp.cells.iter().map(|c| (c.clone(), [0; 3])).collect();
    if let Some(t) = &bp.telescope {
        let n = segments.clamp(t.min, t.max) as i32;
        for k in 0..n {
            cells.extend(t.cells.iter().map(|c| (c.clone(), t.step.map(|s| s * k))));
        }
        cells.extend(t.tail.iter().map(|c| (c.clone(), t.step.map(|s| s * n))));
    }
    let mut out: Vec<PreviewCell> = cells
        .into_iter()
        .map(|(c, shift)| {
            let [x, y, z] =
                facing.rotate([c.at[0] + shift[0], c.at[1] + shift[1], c.at[2] + shift[2]]);
            PreviewCell {
                pos: BlockPos::new(
                    origin.x + coord(x),
                    origin.y + coord(y),
                    origin.z + coord(z),
                ),
                allowed: allowed(&c).to_vec(),
            }
        })
        .collect();
    out.sort_by_key(|c| c.pos);
    out
}

/// 炉衬 `tier`（1 至 3）的最高炉温（毫度）：2,000、3,000、4,500 度；其他档位返回 `None`。
pub fn liner_max_mdeg(tier: u8) -> Option<u32> {
    match tier {
        1 => Some(2_000_000),
        2 => Some(3_000_000),
        3 => Some(4_500_000),
        _ => None,
    }
}

/// 设定目标温度失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetError {
    /// 炉衬档位不存在。
    NoLiner,
    /// 配方温度高于炉衬上限，该炉衬不能做这条配方。
    RecipeAboveLiner,
    /// 目标低于配方温度。
    BelowRecipe,
    /// 目标高于炉衬上限。
    AboveLiner,
}

/// 校验玩家设定的目标温度：不低于配方温度，不高于炉衬上限。
pub fn check_target(
    liner_tier: u8,
    recipe_mdeg: u32,
    target_mdeg: u32,
) -> Result<u32, TargetError> {
    let max = liner_max_mdeg(liner_tier).ok_or(TargetError::NoLiner)?;
    if recipe_mdeg > max {
        Err(TargetError::RecipeAboveLiner)
    } else if target_mdeg < recipe_mdeg {
        Err(TargetError::BelowRecipe)
    } else if target_mdeg > max {
        Err(TargetError::AboveLiner)
    } else {
        Ok(target_mdeg)
    }
}

/// 缺耐火砖，不开新批。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissingBrick;

impl MissingBrick {
    /// 订单里显示的原因。
    pub fn reason(self) -> &'static str {
        "缺耐火砖"
    }
}

/// 炉衬磨损计数：已开批数决定何时扣耐火砖。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LinerWear {
    started: u64,
}

impl LinerWear {
    /// 已开工的批数。
    pub fn started(&self) -> u64 {
        self.started
    }

    /// 尝试开新批：第 1、21、41……批从 `bricks` 扣 1 块，没有则不开批；返回本批序号（从 1 起）。
    pub fn try_start(&mut self, bricks: &mut u64) -> Result<u64, MissingBrick> {
        if self.started % BATCHES_PER_BRICK == 0 {
            *bricks = bricks.checked_sub(1).ok_or(MissingBrick)?;
        }
        self.started += 1;
        Ok(self.started)
    }
}

/// 材料加工时长：基准时长乘以硬度系数 `50 + 10 × 硬度` 百分比。
pub fn process_ms(base_ms: u64, hardness: u8) -> u64 {
    base_ms * (50 + 10 * u64::from(hardness)) / 100
}

/// 机房运行 `elapsed_ms` 毫秒累计耗冷却液（毫升），每秒 10 毫升，累计值向下取整。
pub fn room_coolant_ml(elapsed_ms: u64) -> u64 {
    ROOM_COOLANT_ML_PER_S * elapsed_ms / 1000
}

/// 冷却 `ingots` 块热锭耗冷却液（毫升）。
pub fn cooler_coolant_ml(ingots: u64) -> u64 {
    COOLER_COOLANT_ML_PER_INGOT * ingots
}
