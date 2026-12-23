//! 植物生长所需的光照与近水采样。只读 [`Grid`]，未加载区块不视作不透明遮挡。
use mw_world::coord;

use super::water::Grid;
use mw_world::BlockPos;

/// 露天透光检测向上扫描的最大格数。
pub const LIGHT_SKY_RANGE: i32 = 32;
/// 局部发光方块搜索半径（每轴）。
pub const LIGHT_LOCAL_RADIUS: i32 = 4;
/// 植物生长所需的最低局部亮度等级。
pub const LIGHT_MIN_GROWTH: u8 = 7;

fn block_at(grid: &dyn Grid, pos: BlockPos) -> Option<mw_world::BlockId> {
    grid.chunk(pos.chunk()).map(|c| c.get(pos.local()))
}

/// 检查 `pos` 是否有足够光照供植物生长。
///
/// 1. `pos.y + 1 ..= pos.y + 32` 内所有已加载格均非不透明时视为露天透光，返回 `true`；
/// 2. 否则扫描 `dx, dy, dz ∈ -4..=4` 内已加载格，存在 `emission.saturating_sub(dist) >= 7` 返回 `true`；
/// 3. 否则返回 `false`。
pub fn has_growth_light(grid: &dyn Grid, pos: BlockPos) -> bool {
    let mut sky_open = true;
    for dy in 1..=LIGHT_SKY_RANGE {
        let Some(y) = pos.y.checked_add(coord(dy)) else {
            break;
        };
        if let Some(block) = block_at(grid, BlockPos::new(pos.x, y, pos.z)) {
            if grid.is_opaque(block) {
                sky_open = false;
                break;
            }
        }
    }
    if sky_open {
        return true;
    }
    for dy in -LIGHT_LOCAL_RADIUS..=LIGHT_LOCAL_RADIUS {
        let Some(y) = pos.y.checked_add(coord(dy)) else {
            continue;
        };
        for dz in -LIGHT_LOCAL_RADIUS..=LIGHT_LOCAL_RADIUS {
            let Some(z) = pos.z.checked_add(coord(dz)) else {
                continue;
            };
            for dx in -LIGHT_LOCAL_RADIUS..=LIGHT_LOCAL_RADIUS {
                let Some(x) = pos.x.checked_add(coord(dx)) else {
                    continue;
                };
                if let Some(block) = block_at(grid, BlockPos::new(x, y, z)) {
                    let dist = (dx.abs() + dy.abs() + dz.abs()) as u8;
                    if grid.light_emission(block).saturating_sub(dist) >= LIGHT_MIN_GROWTH {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// 检查 `pos` 水平四邻（同一高度）是否有已加载的水。
pub fn has_adjacent_water(grid: &dyn Grid, pos: BlockPos) -> bool {
    const DIRS: [[i32; 3]; 4] = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]];
    DIRS.into_iter().any(|d| {
        let (Some(x), Some(z)) = (
            pos.x.checked_add(coord(d[0])),
            pos.z.checked_add(coord(d[2])),
        ) else {
            return false;
        };
        block_at(grid, BlockPos::new(x, pos.y, z)).is_some_and(|b| grid.is_water(b))
    })
}

/// 检查 `pos` 水平 `radius` 格内（同一高度）是否有已加载的水。
pub fn has_water_within(grid: &dyn Grid, pos: BlockPos, radius: i32) -> bool {
    let r = radius.max(0);
    for dz in -r..=r {
        let Some(z) = pos.z.checked_add(coord(dz)) else {
            continue;
        };
        for dx in -r..=r {
            if dx == 0 && dz == 0 {
                continue;
            }
            let Some(x) = pos.x.checked_add(coord(dx)) else {
                continue;
            };
            if block_at(grid, BlockPos::new(x, pos.y, z)).is_some_and(|b| grid.is_water(b)) {
                return true;
            }
        }
    }
    false
}
