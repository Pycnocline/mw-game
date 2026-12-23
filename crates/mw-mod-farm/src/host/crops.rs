//! 露天耕地能种的作物：种子与产物键名、四个外观阶段方块，以及宿主用的作物表。
//! 作物表在 `data/field_crops.json`。

use mw_crops::CropTable;

/// 一种露天作物。
#[derive(Debug, PartialEq, Eq)]
pub struct FieldCrop {
    /// 作物表里的标识。
    pub id: &'static str,
    /// 种子物品键名。
    pub seed: &'static str,
    /// 收获物物品键名。
    pub produce: &'static str,
    /// 生长阶段数，与 `data/crops.json` 一致。
    pub stages: u8,
    /// 外观阶段 1 到 4 的方块名。
    pub blocks: [&'static str; 4],
}

macro_rules! crop {
    ($id:literal, $stages:literal) => {
        crop!($id, $stages, concat!("produce_", $id))
    };
    ($id:literal, $stages:literal, $produce:expr) => {
        FieldCrop {
            id: $id,
            seed: concat!("seed_", $id),
            produce: $produce,
            stages: $stages,
            blocks: [
                concat!("base:crop_", $id, "_s1"),
                concat!("base:crop_", $id, "_s2"),
                concat!("base:crop_", $id, "_s3"),
                concat!("base:crop_", $id, "_s4"),
            ],
        }
    };
}

/// 露天作物表。小麦排第一，它的气候窗口比分片数据宽一档，保持原有手感。
pub const FIELD_CROPS: [FieldCrop; 13] = [
    crop!("wheat", 4),
    crop!("rye", 4),
    crop!("rice", 4),
    crop!("maize", 4),
    crop!("carrot", 3),
    crop!("cabbage", 4),
    crop!("potato", 4),
    crop!("bean", 3),
    crop!("pumpkin", 5),
    crop!("tomato", 4),
    crop!("chili", 4),
    crop!("melon", 5),
    crop!("berry", 3, "berry"),
];

/// 按种子物品键名找作物。
pub fn crop_of_seed(item: &str) -> Option<&'static FieldCrop> {
    FIELD_CROPS.iter().find(|c| c.seed == item)
}

/// 按作物标识找作物，接受 `base:crop_<id>`。
pub fn crop_of_id(id: &str) -> Option<&'static FieldCrop> {
    let id = id.strip_prefix("base:crop_").unwrap_or(id);
    FIELD_CROPS.iter().find(|c| c.id == id)
}

/// 按阶段方块名找作物和外观阶段（1 到 4）。
pub fn crop_of_block(name: &str) -> Option<(&'static FieldCrop, u8)> {
    FIELD_CROPS.iter().find_map(|c| {
        let i = c.blocks.iter().position(|&b| b == name)?;
        Some((c, i as u8 + 1))
    })
}

/// 全部阶段方块名。
pub fn crop_blocks() -> impl Iterator<Item = &'static str> {
    FIELD_CROPS.iter().flat_map(|c| c.blocks)
}

/// 作物表里的第 `stage` 阶段显示成第几个外观阶段：首尾对齐，中间按比例。
pub fn visual_stage(stage: u8, stages: u8) -> u8 {
    let stage = stage.clamp(1, stages.max(1));
    if stages <= 1 {
        return 4;
    }
    (1 + u32::from(stage - 1) * 3 / u32::from(stages - 1)) as u8
}

/// 宿主用的作物表，顺序与 [`FIELD_CROPS`] 一致。气候窗口与阶段数同 `data/crops.json`，
/// 节奏沿用单机小麦（每阶段 10 秒），小麦的气候窗口比分片数据宽一档。
pub(super) fn field_table() -> CropTable {
    let table = CropTable::from_json(include_str!("../../data/field_crops.json"));
    table.expect("露天作物表有效")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_and_list_agree() {
        let table = field_table();
        assert_eq!(table.defs.len(), FIELD_CROPS.len());
        for (def, crop) in table.defs.iter().zip(&FIELD_CROPS) {
            let listed = (crop.id, crop.stages, crop.produce);
            assert_eq!((def.id.as_str(), def.stages, def.produce.as_str()), listed);
        }
    }
}
