//! 地形雕刻规划：高程平滑、自然表层分层与排液。

use crate::region::Region;
use crate::world_ops::{
    check_bounds, check_region_bounds, SculptError, SculptWorld, MAX_RADIUS, MAX_SMOOTH_ITERATIONS,
};
use mw_world::{BlockId, BlockPos, Coord, AIR};

/// 使用 3×3 加权平均对选区列高程做 `iterations` 次平滑，保留原有表层与下层材质。
pub fn plan_smooth<W: SculptWorld + ?Sized>(
    world: &W,
    region: Region,
    iterations: u32,
) -> Result<Vec<(BlockPos, BlockId)>, SculptError> {
    if iterations > MAX_SMOOTH_ITERATIONS {
        return Err(SculptError::InvalidParam(format!(
            "smooth iterations exceed max {MAX_SMOOTH_ITERATIONS}"
        )));
    }
    if iterations == 0 {
        return Ok(Vec::new());
    }
    check_region_bounds(region)?;
    let [sx, _, sz] = region.size();
    let (w, d) = (sx as usize, sz as usize);
    let mut orig_h: Vec<Option<Coord>> = vec![None; w * d];
    let mut top_mat: Vec<BlockId> = vec![AIR; w * d];
    let mut sub_mat: Vec<BlockId> = vec![AIR; w * d];

    for cz in 0..d {
        for cx in 0..w {
            let x = region.min.x + cx as Coord;
            let z = region.min.z + cz as Coord;
            let col = cz * w + cx;
            for y in (region.min.y..=region.max.y).rev() {
                let pos = BlockPos::new(x, y, z);
                let Some(id) = world.block(pos) else {
                    return Err(SculptError::UnloadedChunk(pos.chunk()));
                };
                if world.is_solid(id) {
                    orig_h[col] = Some(y);
                    top_mat[col] = id;
                    let below = pos.offset([0, -1, 0]);
                    sub_mat[col] = world
                        .block(below)
                        .filter(|&b| world.is_solid(b))
                        .unwrap_or(id);
                    break;
                }
            }
        }
    }

    let mut heights = orig_h.clone();
    let mut next_h = heights.clone();
    for _ in 0..iterations {
        for cz in 0..d {
            for cx in 0..w {
                let col = cz * w + cx;
                if heights[col].is_none() {
                    next_h[col] = None;
                    continue;
                }
                let mut sum = 0i64;
                let mut weight = 0i64;
                for dz in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let nx = cx as i32 + dx;
                        let nz = cz as i32 + dz;
                        if nx < 0 || nz < 0 || nx >= w as i32 || nz >= d as i32 {
                            continue;
                        }
                        if let Some(h) = heights[nz as usize * w + nx as usize] {
                            let kw = match dx.abs() + dz.abs() {
                                0 => 4,
                                1 => 2,
                                _ => 1,
                            };
                            sum += i64::from(h) * kw;
                            weight += kw;
                        }
                    }
                }
                let avg = ((sum as f64) / (weight as f64)).round() as Coord;
                next_h[col] = Some(avg.clamp(region.min.y, region.max.y));
            }
        }
        std::mem::swap(&mut heights, &mut next_h);
    }

    let mut edits = Vec::new();
    for cz in 0..d {
        for cx in 0..w {
            let col = cz * w + cx;
            let (Some(old_y), Some(new_y)) = (orig_h[col], heights[col]) else {
                continue;
            };
            if old_y == new_y {
                continue;
            }
            let x = region.min.x + cx as Coord;
            let z = region.min.z + cz as Coord;
            if new_y < old_y {
                for y in (new_y + 1)..=old_y {
                    edits.push((BlockPos::new(x, y, z), AIR));
                }
                edits.push((BlockPos::new(x, new_y, z), top_mat[col]));
            } else {
                for y in old_y..new_y {
                    edits.push((BlockPos::new(x, y, z), sub_mat[col]));
                }
                edits.push((BlockPos::new(x, new_y, z), top_mat[col]));
            }
        }
    }
    Ok(edits)
}

/// 将选区实心体按距暴露面的深度重铺：顶层 `top`、其下 3 层 `sub`、更深处 `deep`。
pub fn plan_naturalize<W: SculptWorld + ?Sized>(
    world: &W,
    region: Region,
    top: BlockId,
    sub: BlockId,
    deep: BlockId,
) -> Result<Vec<(BlockPos, BlockId)>, SculptError> {
    check_region_bounds(region)?;
    let mut edits = Vec::new();
    for z in region.min.z..=region.max.z {
        for x in region.min.x..=region.max.x {
            let above_top = BlockPos::new(x, region.max.y.saturating_add(1), z);
            let mut depth = match world.block(above_top) {
                Some(id) if world.is_solid(id) => 1u32,
                _ => 0u32,
            };
            for y in (region.min.y..=region.max.y).rev() {
                let pos = BlockPos::new(x, y, z);
                let Some(id) = world.block(pos) else {
                    return Err(SculptError::UnloadedChunk(pos.chunk()));
                };
                if !world.is_solid(id) {
                    depth = 0;
                    continue;
                }
                let mat = if depth == 0 {
                    top
                } else if depth <= 3 {
                    sub
                } else {
                    deep
                };
                edits.push((pos, mat));
                depth = depth.saturating_add(1);
            }
        }
    }
    Ok(edits)
}

/// 清除以 `center` 为中心、`radius` 为欧氏半径球体内的全部液体方块。
pub fn plan_drain<W: SculptWorld + ?Sized>(
    world: &W,
    center: BlockPos,
    radius: u32,
) -> Result<Vec<(BlockPos, BlockId)>, SculptError> {
    if radius > MAX_RADIUS {
        return Err(SculptError::InvalidParam(format!(
            "drain radius exceeds max {MAX_RADIUS}"
        )));
    }
    check_bounds(center)?;
    let r = radius as i32;
    let r_sq = i64::from(r) * i64::from(r);
    let mut edits = Vec::new();
    for dy in -r..=r {
        for dz in -r..=r {
            for dx in -r..=r {
                let d_sq = i64::from(dx) * i64::from(dx)
                    + i64::from(dy) * i64::from(dy)
                    + i64::from(dz) * i64::from(dz);
                if d_sq > r_sq {
                    continue;
                }
                let pos = center.offset([dx, dy, dz]);
                check_bounds(pos)?;
                let Some(id) = world.block(pos) else {
                    return Err(SculptError::UnloadedChunk(pos.chunk()));
                };
                if world.is_liquid(id) {
                    edits.push((pos, AIR));
                }
            }
        }
    }
    Ok(edits)
}
