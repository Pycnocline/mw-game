//! 自然植物（仙人掌、藤蔓、芦苇）单步生长核对。
use mw_world::coord;

use super::wild_plant::{WildPlantKind, WildPlantState};
use mw_crops::plant::PlantBlock;
use mw_world::BlockPos;

/// 单次自然植物生长核对的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WildGrowthStep {
    /// 可向目标格写入新节。
    Grow((BlockPos, &'static str)),
    /// 已达目标高度/长度，停止跟踪。
    Done,
    /// 暂不满足条件，推迟重试。
    Blocked(PlantBlock),
    /// 根方块已被替换或拆除，停止跟踪。
    Missing,
}

fn is_water_name(name: &str) -> bool {
    name == "base:water" || name.starts_with("base:water_")
}

fn horizontal_neighbors_air(next: BlockPos, name_at: &dyn Fn(BlockPos) -> Option<String>) -> bool {
    const DIRS: [[i32; 2]; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];
    DIRS.into_iter().all(|[dx, dz]| {
        let (Some(x), Some(z)) = (next.x.checked_add(coord(dx)), next.z.checked_add(coord(dz)))
        else {
            return false;
        };
        name_at(BlockPos::new(x, next.y, z)).as_deref() == Some("base:air")
    })
}

/// 核对自然植物在当前世界快照下的下一步生长行为。
pub fn growth_edit(
    _seed: i64,
    pos: BlockPos,
    state: WildPlantState,
    name_at: &dyn Fn(BlockPos) -> Option<String>,
) -> WildGrowthStep {
    growth_edit_checked(pos, state, None, name_at)
}

pub(super) fn growth_edit_checked(
    pos: BlockPos,
    state: WildPlantState,
    wet_override: Option<bool>,
    name_at: &dyn Fn(BlockPos) -> Option<String>,
) -> WildGrowthStep {
    let Some(root) = name_at(pos) else {
        return WildGrowthStep::Blocked(PlantBlock::Space);
    };
    if root != state.kind.block_name() {
        return WildGrowthStep::Missing;
    }
    if state.kind == WildPlantKind::Berry {
        // 不长个子，到时原地换回结果的样子。
        return WildGrowthStep::Grow((pos, super::data::BERRY_BUSH));
    }
    let dy_dir = if state.kind == WildPlantKind::Vine {
        -1
    } else {
        1
    };
    let Some(base_y) = pos.y.checked_sub(coord(dy_dir)) else {
        return WildGrowthStep::Blocked(PlantBlock::Soil);
    };
    let base = BlockPos::new(pos.x, base_y, pos.z);
    let Some(base_name) = name_at(base) else {
        return WildGrowthStep::Blocked(PlantBlock::Space);
    };
    if !state.kind.is_base_ok(&base_name) {
        return WildGrowthStep::Blocked(PlantBlock::Soil);
    }
    if state.kind == WildPlantKind::Reed {
        let wet = wet_override.unwrap_or_else(|| {
            const DIRS: [[i32; 2]; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];
            DIRS.into_iter().any(|[dx, dz]| {
                let (Some(x), Some(z)) =
                    (base.x.checked_add(coord(dx)), base.z.checked_add(coord(dz)))
                else {
                    return false;
                };
                name_at(BlockPos::new(x, base.y, z)).is_some_and(|n| is_water_name(&n))
            })
        });
        if !wet {
            return WildGrowthStep::Blocked(PlantBlock::Dry);
        }
    }
    let mut len: u8 = 1;
    while len < state.max_height {
        let Some(ny) = pos.y.checked_add(coord(dy_dir * i32::from(len))) else {
            return WildGrowthStep::Blocked(PlantBlock::Space);
        };
        let next = BlockPos::new(pos.x, ny, pos.z);
        match name_at(next) {
            Some(n) if n == state.kind.block_name() => len += 1,
            Some(n) if n == "base:air" => {
                if state.kind == WildPlantKind::Cactus && !horizontal_neighbors_air(next, name_at) {
                    return WildGrowthStep::Blocked(PlantBlock::Space);
                }
                return WildGrowthStep::Grow((next, state.kind.block_name()));
            }
            _ => return WildGrowthStep::Blocked(PlantBlock::Space),
        }
    }
    WildGrowthStep::Done
}
