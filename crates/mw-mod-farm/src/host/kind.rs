//! 手持物与目标方块决定的农耕与植物交互。

use super::crops::{crop_of_seed, FieldCrop};
use super::data::{crop_stage_of, BERRY_BUSH, COMPOST, CROP_STICK, FARMLAND_BLOCK, WOODEN_HOE};
use super::sapling::{is_sapling_block, sapling_for_item};
use super::wild_plant::WildPlantKind;

/// 手持物与目标方块决定的交互种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UseKind {
    /// 木锄点泥土或草地：开垦成耕地。
    Till,
    /// 露天作物的种子点耕地：种下，上方须为空气。
    Plant(&'static FieldCrop),
    /// 作物架点耕地：在上方立一根空架，等相邻成熟作物杂交。
    PlaceStick,
    /// 点结果的野浆果丛：采浆果。
    PickBush,
    /// 点作物方块：收获。
    Harvest,
    /// 树苗点泥土或草地：种在上方。
    PlantSapling(&'static str),
    /// 自然植物（仙人掌、藤蔓、芦苇）种植。
    PlantWild(WildPlantKind),
    /// 堆肥点耕地或作物：给这块地补养分或催熟。
    Feed,
    /// 堆肥点树苗：催熟。
    FeedSapling,
    /// 堆肥点自然植物：催熟。
    FeedWild,
}

/// 按目标方块名与手持物键名分类交互，不查农田状态。
pub fn use_kind(block: &str, held: Option<&str>) -> Option<UseKind> {
    if block == BERRY_BUSH {
        return Some(UseKind::PickBush);
    }
    let soil = matches!(block, "base:dirt" | "base:grass" | "base:topsoil_loam");
    if let Some(sapling) = held.and_then(sapling_for_item).filter(|_| soil) {
        return Some(UseKind::PlantSapling(sapling));
    }
    let field = block == FARMLAND_BLOCK || crop_stage_of(block).is_some();
    if held == Some(COMPOST) {
        if field {
            return Some(UseKind::Feed);
        }
        if is_sapling_block(block) {
            return Some(UseKind::FeedSapling);
        }
        if WildPlantKind::from_block(block).is_some() {
            return Some(UseKind::FeedWild);
        }
    }
    if let Some(kind) = held.and_then(WildPlantKind::from_item) {
        if kind.is_base_ok(block) {
            return Some(UseKind::PlantWild(kind));
        }
    }
    if matches!(block, "base:dirt" | "base:grass") && held == Some(WOODEN_HOE) {
        Some(UseKind::Till)
    } else if held == Some(CROP_STICK) && block == FARMLAND_BLOCK {
        Some(UseKind::PlaceStick)
    } else if let Some(crop) = held
        .and_then(crop_of_seed)
        .filter(|_| block == FARMLAND_BLOCK)
    {
        Some(UseKind::Plant(crop))
    } else if crop_stage_of(block).is_some() {
        Some(UseKind::Harvest)
    } else {
        None
    }
}
