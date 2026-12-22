//! 手持物与目标方块决定的农耕交互。

use super::data::{crop_stage_of, COMPOST, FARMLAND_BLOCK, SEED_WHEAT, WOODEN_HOE};
use super::sapling::sapling_for_item;

/// 手持物与目标方块决定的交互种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UseKind {
    /// 木锄点泥土或草地：开垦成耕地。
    Till,
    /// 小麦种子点耕地：种下，上方须为空气。
    Plant,
    /// 点作物方块：收获。
    Harvest,
    /// 树苗点泥土或草地：种在上方。
    PlantSapling(&'static str),
    /// 堆肥点耕地或作物：给这块地补养分。
    Feed,
}

/// 按目标方块名与手持物键名分类交互，不查农田状态。
pub fn use_kind(block: &str, held: Option<&str>) -> Option<UseKind> {
    let soil = matches!(block, "base:dirt" | "base:grass" | "base:topsoil_loam");
    if let Some(sapling) = held.and_then(sapling_for_item).filter(|_| soil) {
        return Some(UseKind::PlantSapling(sapling));
    }
    let field = block == FARMLAND_BLOCK || crop_stage_of(block).is_some();
    if held == Some(COMPOST) && field {
        return Some(UseKind::Feed);
    }
    if matches!(block, "base:dirt" | "base:grass") && held == Some(WOODEN_HOE) {
        Some(UseKind::Till)
    } else if block == FARMLAND_BLOCK && held == Some(SEED_WHEAT) {
        Some(UseKind::Plant)
    } else if crop_stage_of(block).is_some() {
        Some(UseKind::Harvest)
    } else {
        None
    }
}
