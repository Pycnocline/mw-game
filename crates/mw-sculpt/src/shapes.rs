//! 参数化三维几何规划：球/椭球、柱/椭圆柱与金字塔。

use mw_world::{BlockId, BlockPos};

use crate::pattern::Pattern;
use crate::world_ops::{check_bounds, SculptError, MAX_HEIGHT, MAX_RADIUS};

/// 规划以 `center` 为中心的椭球或球体，支持实心与空心外壳。
pub fn plan_sphere(
    center: BlockPos,
    rx: u32,
    ry: u32,
    rz: u32,
    hollow: bool,
    pattern: &Pattern,
    max_cells: usize,
) -> Result<Vec<(BlockPos, BlockId)>, SculptError> {
    if rx > MAX_RADIUS || ry > MAX_RADIUS || rz > MAX_RADIUS {
        return Err(SculptError::InvalidParam(format!(
            "sphere radius exceeds max {MAX_RADIUS}"
        )));
    }
    check_bounds(center)?;
    let (ix, iy, iz) = (rx as i32, ry as i32, rz as i32);
    let inside = |dx: i32, dy: i32, dz: i32| -> bool {
        let fx = dx as f64 / (rx as f64 + 0.5);
        let fy = dy as f64 / (ry as f64 + 0.5);
        let fz = dz as f64 / (rz as f64 + 0.5);
        fx * fx + fy * fy + fz * fz <= 1.0
    };
    let mut edits = Vec::new();
    for dy in -iy..=iy {
        for dz in -iz..=iz {
            for dx in -ix..=ix {
                if !inside(dx, dy, dz) {
                    continue;
                }
                if hollow
                    && inside(dx - 1, dy, dz)
                    && inside(dx + 1, dy, dz)
                    && inside(dx, dy - 1, dz)
                    && inside(dx, dy + 1, dz)
                    && inside(dx, dy, dz - 1)
                    && inside(dx, dy, dz + 1)
                {
                    continue;
                }
                push_bounded(&mut edits, center.offset([dx, dy, dz]), pattern, max_cells)?;
            }
        }
    }
    Ok(edits)
}

/// 规划底面中心在 `center`、向 `+Y` 延伸 `height` 层的竖直椭圆柱。
pub fn plan_cylinder(
    center: BlockPos,
    rx: u32,
    rz: u32,
    height: u32,
    hollow: bool,
    pattern: &Pattern,
    max_cells: usize,
) -> Result<Vec<(BlockPos, BlockId)>, SculptError> {
    if rx > MAX_RADIUS || rz > MAX_RADIUS {
        return Err(SculptError::InvalidParam(format!(
            "cylinder radius exceeds max {MAX_RADIUS}"
        )));
    }
    if height == 0 || height > MAX_HEIGHT {
        return Err(SculptError::InvalidParam(format!(
            "cylinder height must be in 1..={MAX_HEIGHT}"
        )));
    }
    check_bounds(center)?;
    let (ix, iz) = (rx as i32, rz as i32);
    let inside = |dx: i32, dz: i32| -> bool {
        let fx = dx as f64 / (rx as f64 + 0.5);
        let fz = dz as f64 / (rz as f64 + 0.5);
        fx * fx + fz * fz <= 1.0
    };
    let mut edits = Vec::new();
    for dy in 0..height as i32 {
        for dz in -iz..=iz {
            for dx in -ix..=ix {
                if !inside(dx, dz) {
                    continue;
                }
                if hollow
                    && inside(dx - 1, dz)
                    && inside(dx + 1, dz)
                    && inside(dx, dz - 1)
                    && inside(dx, dz + 1)
                {
                    continue;
                }
                push_bounded(&mut edits, center.offset([dx, dy, dz]), pattern, max_cells)?;
            }
        }
    }
    Ok(edits)
}

/// 规划底面中心在 `center`、高度与底半边为 `size` 的四角金字塔。
///
/// 第 `dy` 层（`0..size`）的半宽为 `size - 1 - dy`，顶层收束为单格尖端。
pub fn plan_pyramid(
    center: BlockPos,
    size: u32,
    hollow: bool,
    pattern: &Pattern,
    max_cells: usize,
) -> Result<Vec<(BlockPos, BlockId)>, SculptError> {
    if size == 0 || size > MAX_RADIUS {
        return Err(SculptError::InvalidParam(format!(
            "pyramid size must be in 1..={MAX_RADIUS}"
        )));
    }
    check_bounds(center)?;
    let mut edits = Vec::new();
    for dy in 0..size as i32 {
        let r = size as i32 - 1 - dy;
        for dz in -r..=r {
            for dx in -r..=r {
                if hollow && dx.abs() < r && dz.abs() < r {
                    continue;
                }
                push_bounded(&mut edits, center.offset([dx, dy, dz]), pattern, max_cells)?;
            }
        }
    }
    Ok(edits)
}

fn push_bounded(
    edits: &mut Vec<(BlockPos, BlockId)>,
    pos: BlockPos,
    pattern: &Pattern,
    max_cells: usize,
) -> Result<(), SculptError> {
    check_bounds(pos)?;
    if edits.len() >= max_cells {
        return Err(SculptError::TooLarge {
            cells: edits.len() as u64 + 1,
            max: max_cells,
        });
    }
    edits.push((pos, pattern.pick(pos)));
    Ok(())
}
