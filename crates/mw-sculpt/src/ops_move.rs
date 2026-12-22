//! 直线、堆叠与平移等位移类体素编辑规划。

use mw_world::{BlockId, BlockPos, AIR};

use crate::pattern::Pattern;
use crate::region::{Direction, Region};
use crate::world_ops::{
    check_bounds, check_region_bounds, SculptError, SculptWorld, MAX_EDIT_CELLS,
};

/// 使用纯整数三维 Bresenham 算法规划连接 `pos1` 与 `pos2` 的线段（含两端点）。
pub fn plan_line(
    pos1: BlockPos,
    pos2: BlockPos,
    pattern: &Pattern,
) -> Result<Vec<(BlockPos, BlockId)>, SculptError> {
    check_bounds(pos1)?;
    check_bounds(pos2)?;
    let dx = (i64::from(pos2.x) - i64::from(pos1.x)).abs();
    let dy = (i64::from(pos2.y) - i64::from(pos1.y)).abs();
    let dz = (i64::from(pos2.z) - i64::from(pos1.z)).abs();
    let steps = dx.max(dy).max(dz);
    if steps + 1 > MAX_EDIT_CELLS as i64 {
        return Err(SculptError::TooLarge {
            cells: (steps + 1) as u64,
            max: MAX_EDIT_CELLS,
        });
    }
    let sx = (pos2.x - pos1.x).signum();
    let sy = (pos2.y - pos1.y).signum();
    let sz = (pos2.z - pos1.z).signum();
    let (mut x, mut y, mut z) = (pos1.x, pos1.y, pos1.z);
    let mut edits = Vec::with_capacity((steps + 1) as usize);
    edits.push((pos1, pattern.pick(pos1)));
    if steps == dx {
        let mut p1 = 2 * dy - dx;
        let mut p2 = 2 * dz - dx;
        while x != pos2.x {
            x += sx;
            if p1 >= 0 {
                y += sy;
                p1 -= 2 * dx;
            }
            if p2 >= 0 {
                z += sz;
                p2 -= 2 * dx;
            }
            p1 += 2 * dy;
            p2 += 2 * dz;
            let p = BlockPos::new(x, y, z);
            edits.push((p, pattern.pick(p)));
        }
    } else if steps == dy {
        let mut p1 = 2 * dx - dy;
        let mut p2 = 2 * dz - dy;
        while y != pos2.y {
            y += sy;
            if p1 >= 0 {
                x += sx;
                p1 -= 2 * dy;
            }
            if p2 >= 0 {
                z += sz;
                p2 -= 2 * dy;
            }
            p1 += 2 * dx;
            p2 += 2 * dz;
            let p = BlockPos::new(x, y, z);
            edits.push((p, pattern.pick(p)));
        }
    } else {
        let mut p1 = 2 * dy - dz;
        let mut p2 = 2 * dx - dz;
        while z != pos2.z {
            z += sz;
            if p1 >= 0 {
                y += sy;
                p1 -= 2 * dz;
            }
            if p2 >= 0 {
                x += sx;
                p2 -= 2 * dz;
            }
            p1 += 2 * dy;
            p2 += 2 * dx;
            let p = BlockPos::new(x, y, z);
            edits.push((p, pattern.pick(p)));
        }
    }
    Ok(edits)
}

/// 规划将选区沿 `dir` 连续复制堆叠 `count` 份。
pub fn plan_stack<W: SculptWorld + ?Sized>(
    world: &W,
    region: Region,
    count: u32,
    dir: Direction,
    max_cells: usize,
) -> Result<Vec<(BlockPos, BlockId)>, SculptError> {
    if count == 0 {
        return Err(SculptError::InvalidParam(
            "stack count must be at least 1".into(),
        ));
    }
    check_region_bounds(region)?;
    let total = region.volume().saturating_mul(u64::from(count));
    if total > max_cells as u64 {
        return Err(SculptError::TooLarge {
            cells: total,
            max: max_cells,
        });
    }
    let size = region.size();
    let [sx, sy, sz] = dir.step();
    let stride = [
        sx * size[0] as i32,
        sy * size[1] as i32,
        sz * size[2] as i32,
    ];
    let mut source = Vec::with_capacity(region.volume() as usize);
    for pos in region.iter_cells() {
        let Some(id) = world.block(pos) else {
            return Err(SculptError::UnloadedChunk(pos.chunk()));
        };
        source.push((pos, id));
    }
    let mut edits = Vec::with_capacity(total as usize);
    for k in 1..=count as i32 {
        let delta = [stride[0] * k, stride[1] * k, stride[2] * k];
        for &(pos, id) in &source {
            let dst = pos.offset(delta);
            check_bounds(dst)?;
            edits.push((dst, id));
        }
    }
    Ok(edits)
}

/// 规划将选区整体沿 `dir` 平移 `dist` 格（先清原址再写目标，避免重叠自擦除）。
pub fn plan_move<W: SculptWorld + ?Sized>(
    world: &W,
    region: Region,
    dist: i32,
    dir: Direction,
    max_cells: usize,
) -> Result<Vec<(BlockPos, BlockId)>, SculptError> {
    if dist == 0 {
        return Ok(Vec::new());
    }
    check_region_bounds(region)?;
    let total = region.volume().saturating_mul(2);
    if total > max_cells as u64 {
        return Err(SculptError::TooLarge {
            cells: total,
            max: max_cells,
        });
    }
    let [sx, sy, sz] = dir.step();
    let delta = [
        sx.saturating_mul(dist),
        sy.saturating_mul(dist),
        sz.saturating_mul(dist),
    ];
    let mut source = Vec::with_capacity(region.volume() as usize);
    for pos in region.iter_cells() {
        let Some(id) = world.block(pos) else {
            return Err(SculptError::UnloadedChunk(pos.chunk()));
        };
        source.push((pos, id));
    }
    let mut edits = Vec::with_capacity(total as usize);
    for &(pos, _) in &source {
        edits.push((pos, AIR));
    }
    for &(pos, id) in &source {
        let dst = pos.offset(delta);
        check_bounds(dst)?;
        edits.push((dst, id));
    }
    Ok(edits)
}
