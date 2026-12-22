//! `"model":"cross"` 方块（花草）的点选范围：按贴图里不透明像素的实际宽高取。

use crate::voxel::models::Models;
use mw_world::{Aabb, UNITS};
use serde_json::Value;

/// 点选盒的最小边长与最小高度（1/32 格），细小的图案也点得中。
const MIN_WIDE: u8 = 12;
const MIN_TALL: u8 = 8;

/// `rgba` 是宽 `width` 像素的方形贴图（首帧）。全透明返回 `None`。
///
/// 高度取全部不透明像素；宽度不算最底下三分之一里贴地的零星草叶，免得花的选框被撑到整格宽
/// （整株都在底部的矮草仍按全部像素算）。
pub fn cross_bounds(rgba: &[u8], width: u32) -> Option<Aabb> {
    let w = width.max(1) as usize;
    let (mut left, mut right, mut top, mut bottom) = (w, 0, w, 0);
    let (mut body_left, mut body_right) = (w, 0);
    for (i, px) in rgba.chunks_exact(4).take(w * w).enumerate() {
        if px[3] >= 128 {
            let (x, y) = (i % w, i / w);
            (left, right) = (left.min(x), right.max(x + 1));
            (top, bottom) = (top.min(y), bottom.max(y + 1));
            if y < w - w / 3 {
                (body_left, body_right) = (body_left.min(x), body_right.max(x + 1));
            }
        }
    }
    if right == 0 {
        return None;
    }
    if body_right > 0 {
        (left, right) = (body_left, body_right);
    }
    let units = |px: usize| (px * usize::from(UNITS)).div_ceil(w) as u8;
    // 两片面片互为镜像，水平范围取左右对称的一边。
    let side = units(left.min(w - right)).min((UNITS - MIN_WIDE) / 2);
    let floor = units(w - bottom).min(UNITS - MIN_TALL);
    let ceil = units(w - top).max(floor + MIN_TALL);
    Some(Aabb::new(
        [side, floor, side],
        [UNITS - side, ceil, UNITS - side],
    ))
}

impl Models {
    /// 登记 `blocks.json` 里全部 `cross` 方块的点选范围。`bounds` 按贴图名给出范围，
    /// 给不出（缺图）的方块不登记，照旧画成整格。
    pub fn add_crosses(
        &mut self,
        blocks_json: &str,
        bounds: &dyn Fn(&str) -> Option<Aabb>,
    ) -> Result<(), String> {
        let root: Value =
            serde_json::from_str(blocks_json).map_err(|e| format!("blocks.json：{e}"))?;
        let table = root
            .get("blocks")
            .and_then(Value::as_object)
            .ok_or("blocks.json 缺少 blocks")?;
        for (name, entry) in table {
            if entry.get("model").and_then(Value::as_str) != Some("cross") {
                continue;
            }
            let texture = entry.get("texture").and_then(Value::as_str);
            if let Some(b) = texture.and_then(bounds) {
                self.crosses.push((name.clone(), b));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile(opaque: &[(usize, usize)]) -> Vec<u8> {
        let mut px = vec![0; 16 * 16 * 4];
        for &(x, y) in opaque {
            px[(y * 16 + x) * 4 + 3] = 255;
        }
        px
    }

    #[test]
    fn bounds_follow_the_opaque_pixels_and_keep_a_minimum_size() {
        // 第 2..14 列、第 6 行到底：左右各留 4 单位，高 20 单位。
        let b = cross_bounds(&tile(&[(2, 6), (13, 15)]), 16).unwrap();
        assert_eq!(b, Aabb::new([4, 0, 4], [28, 20, 28]));
        // 花头在中间、脚边有草叶：宽度只看花，高度到地面。
        let flower = tile(&[(6, 2), (9, 4), (1, 15), (14, 14)]);
        let b = cross_bounds(&flower, 16).unwrap();
        assert_eq!(b, Aabb::new([10, 0, 10], [22, 28, 22]));
        let dot = cross_bounds(&tile(&[(7, 15)]), 16).unwrap();
        assert_eq!(dot, Aabb::new([10, 0, 10], [22, 8, 22]));
        assert_eq!(cross_bounds(&tile(&[]), 16), None);
    }
}
