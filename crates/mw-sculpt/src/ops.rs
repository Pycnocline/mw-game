//! 选区基础编辑规划：填充、替换、墙体、六面、掏空、铺面与分布统计。

use std::collections::BTreeMap;

use mw_world::{BlockId, BlockPos, AIR};

use crate::pattern::{Mask, Pattern};
use crate::region::Region;
use crate::world_ops::{
    check_bounds, check_region_bounds, SculptError, SculptWorld, MAX_EDIT_CELLS,
};

/// 规划整块选区按 `pattern` 填充。
pub fn plan_set(region: Region, pattern: &Pattern) -> Vec<(BlockPos, BlockId)> {
    let mut edits = Vec::with_capacity(region.volume().min(MAX_EDIT_CELLS as u64) as usize);
    for pos in region.iter_cells() {
        edits.push((pos, pattern.pick(pos)));
    }
    edits
}

/// 规划将选区内满足 `from` 遮罩的方块替换为 `to` 模式。
pub fn plan_replace<W: SculptWorld + ?Sized>(
    world: &W,
    region: Region,
    from: &Mask,
    to: &Pattern,
) -> Result<Vec<(BlockPos, BlockId)>, SculptError> {
    check_region_bounds(region)?;
    let mut edits = Vec::new();
    for pos in region.iter_cells() {
        let Some(old) = world.block(pos) else {
            return Err(SculptError::UnloadedChunk(pos.chunk()));
        };
        if from.matches(old) {
            edits.push((pos, to.pick(pos)));
        }
    }
    Ok(edits)
}

/// 规划仅填充选区的四个竖直侧面。
pub fn plan_walls(region: Region, pattern: &Pattern) -> Vec<(BlockPos, BlockId)> {
    let mut edits = Vec::new();
    for pos in region.iter_cells() {
        if pos.x == region.min.x
            || pos.x == region.max.x
            || pos.z == region.min.z
            || pos.z == region.max.z
        {
            edits.push((pos, pattern.pick(pos)));
        }
    }
    edits
}

/// 规划仅填充选区的全部六个表面。
pub fn plan_faces(region: Region, pattern: &Pattern) -> Vec<(BlockPos, BlockId)> {
    let mut edits = Vec::new();
    for pos in region.iter_cells() {
        if pos.x == region.min.x
            || pos.x == region.max.x
            || pos.y == region.min.y
            || pos.y == region.max.y
            || pos.z == region.min.z
            || pos.z == region.max.z
        {
            edits.push((pos, pattern.pick(pos)));
        }
    }
    edits
}

/// 规划将实心体内部掏空为 `fill`，保留距非空气或选区外边界不超过 `thickness` 格的外壳。
pub fn plan_hollow<W: SculptWorld + ?Sized>(
    world: &W,
    region: Region,
    thickness: u32,
    fill: BlockId,
) -> Result<Vec<(BlockPos, BlockId)>, SculptError> {
    if thickness == 0 {
        return Err(SculptError::InvalidParam(
            "hollow thickness must be at least 1".into(),
        ));
    }
    check_region_bounds(region)?;
    let [sx, sy, sz] = region.size();
    let total = region.volume() as usize;
    let mut solid = Vec::with_capacity(total);
    for pos in region.iter_cells() {
        let Some(id) = world.block(pos) else {
            return Err(SculptError::UnloadedChunk(pos.chunk()));
        };
        solid.push(id != AIR);
    }
    let idx = |x: i64, y: i64, z: i64| -> usize {
        ((y as usize) * (sz as usize) + (z as usize)) * (sx as usize) + (x as usize)
    };
    let t = i64::from(thickness);
    let mut edits = Vec::new();
    for y in 0..i64::from(sy) {
        for z in 0..i64::from(sz) {
            for x in 0..i64::from(sx) {
                if !solid[idx(x, y, z)] {
                    continue;
                }
                if x < t
                    || y < t
                    || z < t
                    || x + t >= i64::from(sx)
                    || y + t >= i64::from(sy)
                    || z + t >= i64::from(sz)
                {
                    continue;
                }
                let mut interior = true;
                'check: for dy in -t..=t {
                    for dz in -t..=t {
                        for dx in -t..=t {
                            if !solid[idx(x + dx, y + dy, z + dz)] {
                                interior = false;
                                break 'check;
                            }
                        }
                    }
                }
                if interior {
                    let pos = region.min.offset([x as i32, y as i32, z as i32]);
                    edits.push((pos, fill));
                }
            }
        }
    }
    Ok(edits)
}

/// 规划在选区每列最高实心方块正上方的空气格铺设一层 `pattern`。
pub fn plan_overlay<W: SculptWorld + ?Sized>(
    world: &W,
    region: Region,
    pattern: &Pattern,
) -> Result<Vec<(BlockPos, BlockId)>, SculptError> {
    check_region_bounds(region)?;
    let mut edits = Vec::new();
    for z in region.min.z..=region.max.z {
        for x in region.min.x..=region.max.x {
            for y in (region.min.y..=region.max.y).rev() {
                let pos = BlockPos::new(x, y, z);
                let Some(id) = world.block(pos) else {
                    return Err(SculptError::UnloadedChunk(pos.chunk()));
                };
                if !world.is_solid(id) {
                    continue;
                }
                let above = pos.offset([0, 1, 0]);
                if check_bounds(above).is_ok() && world.block(above) == Some(AIR) {
                    edits.push((above, pattern.pick(above)));
                }
                break;
            }
        }
    }
    Ok(edits)
}

/// 统计选区内各 `BlockId` 的数量，按数量降序排列（同数量按 `BlockId` 升序）。
pub fn distr<W: SculptWorld + ?Sized>(
    world: &W,
    region: Region,
) -> Result<Vec<(BlockId, usize)>, SculptError> {
    check_region_bounds(region)?;
    let mut counts: BTreeMap<BlockId, usize> = BTreeMap::new();
    for pos in region.iter_cells() {
        let Some(id) = world.block(pos) else {
            return Err(SculptError::UnloadedChunk(pos.chunk()));
        };
        *counts.entry(id).or_insert(0) += 1;
    }
    let mut out: Vec<(BlockId, usize)> = counts.into_iter().collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    Ok(out)
}
